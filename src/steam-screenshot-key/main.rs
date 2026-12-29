// SPDX-License-Identifier: AGPL-3.0-or-later
//! Adds a picture of the game in front to its screenshots in Steam when F12 is pressed, or R2 with
//! the PS button held on a PlayStation controller, for a game whose Steam overlay is off.
//!
//! with-refresh-rate starts it beside the game, with SteamAppId and DISPLAY from Steam, and ends
//! it. It loads Valve's libsteam_api.so from its own folder.

use std::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void, CStr, CString};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

type Display = c_void;
type Window = c_ulong;

#[repr(C)]
struct XiEventMask {
    deviceid: c_int,
    mask_len: c_int,
    mask: *mut c_uchar,
}
#[repr(C)]
struct Cookie {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut Display,
    extension: c_int,
    evtype: c_int,
    cookie: c_uint,
    data: *mut c_void,
}
#[repr(C)]
union XEvent {
    cookie: std::mem::ManuallyDrop<Cookie>,
    pad: [c_long; 24],
}
#[repr(C)]
struct RawEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut Display,
    extension: c_int,
    evtype: c_int,
    time: c_ulong,
    deviceid: c_int,
    sourceid: c_int,
    detail: c_int,
}
#[repr(C)]
struct ClassHint {
    name: *mut c_char,
    class: *mut c_char,
}
#[repr(C)]
struct Image {
    width: c_int,
    height: c_int,
    xoffset: c_int,
    format: c_int,
    data: *mut u8,
    byte_order: c_int,
    bitmap_unit: c_int,
    bitmap_bit_order: c_int,
    bitmap_pad: c_int,
    depth: c_int,
    bytes_per_line: c_int,
    bits_per_pixel: c_int,
}

#[link(name = "X11")]
extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut Display;
    fn XDefaultRootWindow(d: *mut Display) -> Window;
    fn XKeysymToKeycode(d: *mut Display, sym: c_ulong) -> c_uchar;
    fn XQueryExtension(
        d: *mut Display,
        name: *const c_char,
        op: *mut c_int,
        ev: *mut c_int,
        err: *mut c_int,
    ) -> c_int;
    fn XPending(d: *mut Display) -> c_int;
    fn XConnectionNumber(d: *mut Display) -> c_int;
    fn XNextEvent(d: *mut Display, e: *mut XEvent) -> c_int;
    fn XGetEventData(d: *mut Display, c: *mut Cookie) -> c_int;
    fn XFreeEventData(d: *mut Display, c: *mut Cookie);
    fn XGetInputFocus(d: *mut Display, w: *mut Window, revert: *mut c_int) -> c_int;
    fn XGetClassHint(d: *mut Display, w: Window, h: *mut ClassHint) -> c_int;
    fn XQueryTree(
        d: *mut Display,
        w: Window,
        root: *mut Window,
        parent: *mut Window,
        kids: *mut *mut Window,
        n: *mut c_uint,
    ) -> c_int;
    fn XGetGeometry(
        d: *mut Display,
        w: Window,
        root: *mut Window,
        x: *mut c_int,
        y: *mut c_int,
        wd: *mut c_uint,
        ht: *mut c_uint,
        b: *mut c_uint,
        depth: *mut c_uint,
    ) -> c_int;
    fn XGetImage(
        d: *mut Display,
        w: Window,
        x: c_int,
        y: c_int,
        wd: c_uint,
        ht: c_uint,
        planes: c_ulong,
        format: c_int,
    ) -> *mut Image;
    fn XDestroyImage(i: *mut Image) -> c_int;
    fn XFree(p: *mut c_void) -> c_int;
    fn XSetErrorHandler(h: extern "C" fn(*mut Display, *mut c_void) -> c_int) -> *mut c_void;
}
#[link(name = "Xi")]
extern "C" {
    fn XIQueryVersion(d: *mut Display, major: *mut c_int, minor: *mut c_int) -> c_int;
    fn XISelectEvents(d: *mut Display, w: Window, m: *mut XiEventMask, n: c_int) -> c_int;
}
extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
    fn poll(fds: *mut PollFd, n: c_ulong, timeout: c_int) -> c_int;
    fn inotify_init1(flags: c_int) -> c_int;
    fn inotify_add_watch(fd: c_int, path: *const c_char, mask: c_uint) -> c_int;
    fn prctl(option: c_int, value: c_ulong) -> c_int;
}
#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}
extern "C" fn ignore(_: *mut Display, _: *mut c_void) -> c_int {
    0
}

const F12: c_ulong = 0xffc9;
const RAW_KEY_PRESS: c_int = 13;
const PS_BUTTON: u16 = 0x13c;
const R2: u16 = 0x139;
const NONBLOCK: c_int = 0o4000;

struct Pad {
    node: String,
    file: File,
    ps_held: bool,
}

impl Pad {
    /// Reads what the controller sent. None once it is gone, otherwise whether R2 went down with
    /// PS held.
    fn chord(&mut self) -> Option<bool> {
        let (mut hit, mut buffer) = (false, [0u8; 24 * 32]);
        loop {
            match self.file.read(&mut buffer) {
                Ok(0) => return None,
                Ok(n) => {
                    for e in buffer[..n].chunks_exact(24) {
                        let (kind, code, value) = (
                            u16::from_ne_bytes([e[16], e[17]]),
                            u16::from_ne_bytes([e[18], e[19]]),
                            i32::from_ne_bytes([e[20], e[21], e[22], e[23]]),
                        );
                        match (kind, code) {
                            (1, PS_BUTTON) => self.ps_held = value != 0,
                            (1, R2) => hit |= value == 1 && self.ps_held,
                            _ => {}
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Some(hit),
                Err(_) => return None,
            }
        }
    }
}

/// Opens the PlayStation controllers that are connected and not open yet.
fn find_pads(pads: &mut Vec<Pad>) {
    for entry in std::fs::read_dir("/sys/class/input").into_iter().flatten().flatten() {
        let node = entry.file_name().to_string_lossy().into_owned();
        let about = |what: &str| {
            std::fs::read_to_string(entry.path().join("device").join(what))
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        if !node.starts_with("event")
            || pads.iter().any(|p| p.node == node)
            || about("id/vendor") != "054c"
            || !about("name").ends_with("Controller")
        {
            continue;
        }
        if let Ok(file) = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(NONBLOCK)
            .open(format!("/dev/input/{node}"))
        {
            pads.push(Pad { node, file, ps_held: false });
        }
    }
}

/// Whether F12 went down, from the X events that wait.
unsafe fn f12(d: *mut Display, op: c_int, key: c_int) -> bool {
    let mut hit = false;
    while XPending(d) > 0 {
        let mut event: XEvent = std::mem::zeroed();
        XNextEvent(d, &mut event);
        let cookie = &mut *event.cookie as *mut Cookie;
        if (*cookie).kind != 35 || (*cookie).extension != op || XGetEventData(d, cookie) == 0 {
            continue;
        }
        hit |= (*cookie).evtype == RAW_KEY_PRESS
            && (*((*cookie).data as *const RawEvent)).detail == key;
        XFreeEventData(d, cookie);
    }
    hit
}

fn log(text: &str) {
    let _ = Command::new("logger").args(["-t", "steam-screenshot-key", "--", text]).status();
    eprintln!("{text}");
}

/// The window that has the keyboard, when it belongs to this Steam game.
unsafe fn game_window(d: *mut Display, app: &str) -> Option<Window> {
    let (mut w, mut revert) = (0, 0);
    XGetInputFocus(d, &mut w, &mut revert);
    let wanted = format!("steam_app_{app}");
    while w > 1 {
        let mut hint = ClassHint { name: std::ptr::null_mut(), class: std::ptr::null_mut() };
        if XGetClassHint(d, w, &mut hint) != 0 {
            let class = CStr::from_ptr(hint.class).to_string_lossy().into_owned();
            XFree(hint.name.cast());
            XFree(hint.class.cast());
            return (class == wanted).then_some(w);
        }
        let (mut root, mut parent, mut kids, mut n) = (0, 0, std::ptr::null_mut(), 0);
        if XQueryTree(d, w, &mut root, &mut parent, &mut kids, &mut n) == 0 {
            return None;
        }
        if !kids.is_null() {
            XFree(kids.cast());
        }
        if parent == root {
            return None;
        }
        w = parent;
    }
    None
}

unsafe fn picture(d: *mut Display, w: Window) -> Option<(u32, u32, Vec<u8>)> {
    let (mut root, mut x, mut y, mut wd, mut ht, mut b, mut depth) = (0, 0, 0, 0, 0, 0, 0);
    if XGetGeometry(d, w, &mut root, &mut x, &mut y, &mut wd, &mut ht, &mut b, &mut depth) == 0 {
        return None;
    }
    let image = XGetImage(d, w, 0, 0, wd, ht, !0, 2);
    if image.is_null() || (*image).bits_per_pixel != 32 {
        return None;
    }
    let mut rgb = Vec::with_capacity((wd * ht * 3) as usize);
    for row in 0..ht as usize {
        let line = std::slice::from_raw_parts(
            (*image).data.add(row * (*image).bytes_per_line as usize),
            wd as usize * 4,
        );
        for p in line.chunks_exact(4) {
            rgb.extend_from_slice(&[p[2], p[1], p[0]]);
        }
    }
    XDestroyImage(image);
    Some((wd, ht, rgb))
}

struct Steam {
    screenshots: *mut c_void,
    add: extern "C" fn(*mut c_void, *const c_char, *const c_char, c_int, c_int) -> u32,
    pump: extern "C" fn(),
}

unsafe fn steam() -> Result<Steam, String> {
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .and_then(|p| Some(p.parent()?.join("libsteam_api.so")))
        .ok_or("no path of its own")?;
    let lib = dlopen(CString::new(path.to_string_lossy().as_bytes()).unwrap().as_ptr(), 2);
    if lib.is_null() {
        return Err(format!("{} does not load", path.display()));
    }
    let find = |name: &str| {
        let p = dlsym(lib, CString::new(name).unwrap().as_ptr());
        if p.is_null() {
            Err(format!("{name} is missing"))
        } else {
            Ok(p)
        }
    };
    let init: extern "C" fn(*mut c_char) -> c_int = std::mem::transmute(find("SteamAPI_InitFlat")?);
    let mut why = [0 as c_char; 1024];
    if init(why.as_mut_ptr()) != 0 {
        return Err(format!(
            "Steam did not accept the connection: {}",
            CStr::from_ptr(why.as_ptr()).to_string_lossy()
        ));
    }
    let get: extern "C" fn() -> *mut c_void =
        std::mem::transmute(find("SteamAPI_SteamScreenshots_v003")?);
    let screenshots = get();
    if screenshots.is_null() {
        return Err("Steam gave no screenshot interface".into());
    }
    Ok(Steam {
        screenshots,
        add: std::mem::transmute(find("SteamAPI_ISteamScreenshots_AddScreenshotToLibrary")?),
        pump: std::mem::transmute(find("SteamAPI_RunCallbacks")?),
    })
}

fn jpeg(width: u32, height: u32, rgb: &[u8], file: &str) -> Result<(), String> {
    let mut magick = Command::new("magick")
        .args([
            "-size",
            &format!("{width}x{height}"),
            "-depth",
            "8",
            "rgb:-",
            "-quality",
            "95",
            file,
        ])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    magick.stdin.take().unwrap().write_all(rgb).map_err(|e| e.to_string())?;
    if magick.wait().map_err(|e| e.to_string())?.success() {
        Ok(())
    } else {
        Err("ImageMagick wrote no picture".into())
    }
}

fn main() {
    let Ok(app) = std::env::var("SteamAppId") else { return log("no SteamAppId, nothing to do") };
    // Steam reads the picture itself and takes it only from a folder it can see.
    let folder =
        format!("{}/.cache/steam-screenshot-key", std::env::var("HOME").unwrap_or_default());
    if std::fs::create_dir_all(&folder).is_err() {
        return log(&format!("cannot make {folder}"));
    }
    let file = format!("{folder}/{}.jpg", std::process::id());
    unsafe {
        // Ends with the program that started it, since Steam counts the game as running until then.
        prctl(1, 15);
        XSetErrorHandler(ignore);
        let d = XOpenDisplay(std::ptr::null());
        if d.is_null() {
            return log("no X display");
        }
        let (mut op, mut ev, mut err) = (0, 0, 0);
        if XQueryExtension(d, c"XInputExtension".as_ptr(), &mut op, &mut ev, &mut err) == 0 {
            return log("no XInput");
        }
        // Raw keys reach this program while the game holds the keyboard only from XInput 2.1 on.
        let (mut major, mut minor) = (2, 2);
        XIQueryVersion(d, &mut major, &mut minor);
        let mut bits = [0u8; 4];
        bits[RAW_KEY_PRESS as usize / 8] |= 1 << (RAW_KEY_PRESS % 8);
        XISelectEvents(
            d,
            XDefaultRootWindow(d),
            &mut XiEventMask { deviceid: 1, mask_len: 4, mask: bits.as_mut_ptr() },
            1,
        );
        let key = XKeysymToKeycode(d, F12) as c_int;

        // A new controller's file appears first and becomes readable a moment later: create and
        // attribute changes.
        let mut plugged = File::from_raw_fd(inotify_init1(NONBLOCK));
        inotify_add_watch(plugged.as_raw_fd(), c"/dev/input".as_ptr(), 0x100 | 0x4);
        let mut pads = Vec::new();
        find_pads(&mut pads);
        log(&format!("waiting for F12 in game {app}, or PS and R2 on {} controllers", pads.len()));

        let mut connected: Option<Steam> = None;
        let mut last: Option<Instant> = None;
        loop {
            let mut pressed = f12(d, op, key);
            pads.retain_mut(|p| p.chord().map(|hit| pressed |= hit).is_some());
            if plugged.read(&mut [0; 4096]).is_ok() {
                find_pads(&mut pads);
            }
            if !pressed {
                let mut fds: Vec<PollFd> = [XConnectionNumber(d), plugged.as_raw_fd()]
                    .into_iter()
                    .chain(pads.iter().map(|p| p.file.as_raw_fd()))
                    .map(|fd| PollFd { fd, events: 1, revents: 0 })
                    .collect();
                poll(fds.as_mut_ptr(), fds.len() as c_ulong, -1);
                continue;
            }
            // A held key repeats.
            if last
                .replace(Instant::now())
                .is_some_and(|t| t.elapsed() < Duration::from_millis(600))
            {
                continue;
            }
            let Some(window) = game_window(d, &app) else { continue };
            let Some((width, height, rgb)) = picture(d, window) else {
                log("the game's window gave no picture");
                continue;
            };
            let added = jpeg(width, height, &rgb, &file).and_then(|()| {
                if connected.is_none() {
                    connected = Some(steam()?);
                }
                add(connected.as_ref().unwrap(), &file, width, height)
            });
            let _ = std::fs::remove_file(&file);
            log(&match added {
                Ok(()) => format!("{width}x{height} picture added to game {app} in Steam"),
                Err(why) => why,
            });
        }
    }
}

/// Steam refuses pictures for a moment after the connection, so it is asked for up to 5 seconds.
fn add(s: &Steam, file: &str, width: u32, height: u32) -> Result<(), String> {
    let path = CString::new(file).unwrap();
    for _ in 0..10 {
        let handle = (s.add)(
            s.screenshots,
            path.as_ptr(),
            std::ptr::null(),
            width as c_int,
            height as c_int,
        );
        for _ in 0..5 {
            (s.pump)();
            std::thread::sleep(Duration::from_millis(100));
        }
        if handle != 0 {
            return Ok(());
        }
    }
    Err("Steam refused the picture".into())
}
