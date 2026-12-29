// SPDX-License-Identifier: AGPL-3.0-or-later
//! Holds the Square Enix logo that Final Fantasy XIII's PC version shows for 0.4 seconds at its
//! start: when the corners of the screen turn white, it pauses the game for the milliseconds
//! given, once. with-refresh-rate starts it beside the game.

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CStr};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

type Display = c_void;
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
}
#[link(name = "X11")]
extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut Display;
    fn XDefaultRootWindow(d: *mut Display) -> c_ulong;
    fn XGetClassHint(d: *mut Display, w: c_ulong, h: *mut ClassHint) -> c_int;
    fn XInternAtom(d: *mut Display, name: *const c_char, only: c_int) -> c_ulong;
    fn XGetWindowProperty(
        d: *mut Display,
        w: c_ulong,
        p: c_ulong,
        from: c_long,
        len: c_long,
        del: c_int,
        want: c_ulong,
        kind: *mut c_ulong,
        format: *mut c_int,
        n: *mut c_ulong,
        left: *mut c_ulong,
        data: *mut *mut c_void,
    ) -> c_int;
    fn XSelectInput(d: *mut Display, w: c_ulong, mask: c_long) -> c_int;
    fn XNextEvent(d: *mut Display, e: *mut [c_long; 24]) -> c_int;
    fn XGetGeometry(
        d: *mut Display,
        w: c_ulong,
        root: *mut c_ulong,
        x: *mut c_int,
        y: *mut c_int,
        wd: *mut c_uint,
        ht: *mut c_uint,
        b: *mut c_uint,
        depth: *mut c_uint,
    ) -> c_int;
    fn XGetImage(
        d: *mut Display,
        w: c_ulong,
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
extern "C" {
    fn kill(pid: c_int, signal: c_int) -> c_int;
    fn prctl(option: c_int, value: c_ulong) -> c_int;
}
extern "C" fn ignore(_: *mut Display, _: *mut c_void) -> c_int {
    0
}

fn log(text: &str) {
    let _ = Command::new("logger").args(["-t", "ffxiii-logo-hold", "--", text]).status();
    eprintln!("{text}");
}

fn game() -> Option<c_int> {
    std::fs::read_dir("/proc").ok()?.flatten().find_map(|p| {
        let pid = p.file_name().to_str()?.parse().ok()?;
        let line = std::fs::read(p.path().join("cmdline")).ok()?;
        let program = String::from_utf8_lossy(line.split(|b| *b == 0).next()?).into_owned();
        program.ends_with("ffxiiiimg.exe").then_some(pid)
    })
}

/// The window in front, with its size, when it belongs to this game or its launcher.
unsafe fn window(d: *mut Display) -> Option<(c_ulong, c_int, c_int)> {
    let (mut kind, mut format, mut n, mut left, mut data) = (0, 0, 0, 0, std::ptr::null_mut());
    if XGetWindowProperty(
        d,
        XDefaultRootWindow(d),
        XInternAtom(d, c"_NET_ACTIVE_WINDOW".as_ptr(), 0),
        0,
        1,
        0,
        0,
        &mut kind,
        &mut format,
        &mut n,
        &mut left,
        &mut data,
    ) != 0
        || data.is_null()
    {
        return None;
    }
    let w = if n == 1 && format == 32 { *(data as *const c_ulong) } else { 0 };
    XFree(data);
    let mut hint = ClassHint { name: std::ptr::null_mut(), class: std::ptr::null_mut() };
    if w == 0 || XGetClassHint(d, w, &mut hint) == 0 {
        return None;
    }
    let ours = CStr::from_ptr(hint.class).to_bytes() == b"steam_app_292120";
    XFree(hint.name.cast());
    XFree(hint.class.cast());
    let (mut r, mut x, mut y, mut wd, mut ht, mut b, mut depth) = (0, 0, 0, 0, 0, 0, 0);
    (ours && XGetGeometry(d, w, &mut r, &mut x, &mut y, &mut wd, &mut ht, &mut b, &mut depth) != 0)
        .then_some((w, wd as c_int, ht as c_int))
}

unsafe fn white(d: *mut Display, w: c_ulong, x: c_int, y: c_int) -> bool {
    let image = XGetImage(d, w, x, y, 1, 1, !0, 2);
    if image.is_null() {
        return false;
    }
    let p = std::slice::from_raw_parts((*image).data, 3);
    let lit = p.iter().all(|c| *c >= 253);
    XDestroyImage(image);
    lit
}

fn main() {
    let Some(hold) =
        std::env::args().nth(1).and_then(|a| a.parse::<u64>().ok()).filter(|ms| *ms <= 5000)
    else {
        return log("needs the milliseconds to hold, 5000 at most");
    };
    unsafe {
        // Ends with the program that started it, since Steam counts the game as running until then.
        prctl(1, 15);
        XSetErrorHandler(ignore);
        let d = XOpenDisplay(std::ptr::null());
        if d.is_null() {
            return log("no X display");
        }
        // The launcher comes first; the game's own window then becomes the active one, which X
        // reports.
        XSelectInput(d, XDefaultRootWindow(d), 1 << 22);
        let pid = loop {
            if window(d).is_some() {
                if let Some(p) = game() {
                    break p;
                }
            }
            XNextEvent(d, &mut [0; 24]);
        };
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(40) {
            sleep(Duration::from_millis(15));
            let Some((w, wide, high)) =
                window(d).filter(|(_, wide, high)| *wide >= 1280 && *high >= 720)
            else {
                continue;
            };
            if ![(8, 8), (wide - 9, 8), (8, high - 9), (wide - 9, high - 9)]
                .into_iter()
                .all(|(x, y)| white(d, w, x, y))
            {
                continue;
            }
            // Should this program be ended during the pause, the shell still lets the game go on.
            let spare = Command::new("sh")
                .args(["-c", &format!("sleep {}; kill -CONT {pid}", hold as f64 / 1000.0 + 1.0)])
                .spawn();
            if spare.is_err() {
                return log("no shell, the game is left alone");
            }
            kill(pid, 19);
            sleep(Duration::from_millis(hold));
            kill(pid, 18);
            log(&format!(
                "held the logo for {hold} ms, {} ms after its window came up",
                started.elapsed().as_millis() as u64 - hold
            ));
            let _ = spare.unwrap().wait();
            return;
        }
        log("no logo seen in 40 s");
    }
}
