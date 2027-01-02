// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lets Spotify's top row move its window on Linux, and minimise, maximise and
//! close it.
//!
//! Spotify's pages mark that row as a drag area, but on Linux dragging it does
//! nothing. Loaded with LD_PRELOAD, this wraps the calls Spotify makes into CEF:
//! it hands the areas to the window, less the menu button that lies over them,
//! and it asks for a window without a system frame, which CEF then lets the user
//! resize by its edges. The buttons are drawn in the page by buttons.js.
//!
//! The offsets are those of CEF 146. Every struct starts with its own size, and
//! one whose size differs is left alone, so a Spotify with another layout runs
//! as it would without this. One that crashes within ten seconds of two starts
//! in a row also runs without it, until its CEF changes.

use std::ffi::{c_char, c_int, c_void};
use std::mem::transmute;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use std::{env, fs, thread};

type Object = *mut usize;

const CLIENT: usize = 192;
const DRAG_HANDLER: usize = 56;
const DISPLAY_HANDLER: usize = 144;
const BROWSER: usize = 208;
const FRAME: usize = 248;
const BROWSER_VIEW: usize = 488;
const WINDOW: usize = 888;
const WINDOW_DELEGATE: usize = 312;
const MENU_BUTTON: usize = 608;

const ADD_REF: usize = 8;
const RELEASE: usize = 16;
const GET_DISPLAY_HANDLER: usize = 72;
const GET_DRAG_HANDLER: usize = 88;
const REGIONS_CHANGED: usize = 48;
const CONSOLE_MESSAGE: usize = 88;
const GET_MAIN_FRAME: usize = 152;
const RUN_SCRIPT: usize = 152;
const GET_WINDOW: usize = 128;
const POINT_TO_WINDOW: usize = 424;
const IS_VALID: usize = 96;
const BOUNDS_IN_SCREEN: usize = 200;
const CLOSE: usize = 584;
const MAXIMISE: usize = 648;
const MINIMISE: usize = 656;
const RESTORE: usize = 664;
const IS_MAXIMISED: usize = 680;
const CLIENT_AREA_IN_SCREEN: usize = 792;
const SET_REGIONS: usize = 800;
const IS_FRAMELESS: usize = 208;

#[repr(C)]
#[derive(Clone, Copy)]
struct Region {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    draggable: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
}

/// CEF's UTF-16 string.
#[repr(C)]
struct Text {
    start: *const u16,
    length: usize,
    free: usize,
}

type GetHandler = unsafe extern "C" fn(Object) -> Object;
type RegionsChanged = unsafe extern "C" fn(Object, Object, Object, usize, *const Region);
type ConsoleMessage =
    unsafe extern "C" fn(Object, Object, c_int, *const Text, *const Text, c_int) -> c_int;

static GET_HANDLER: AtomicUsize = AtomicUsize::new(0);
static CHANGED: AtomicUsize = AtomicUsize::new(0);
static GET_DISPLAY: AtomicUsize = AtomicUsize::new(0);
static MESSAGE: AtomicUsize = AtomicUsize::new(0);
static BUTTONS: Mutex<Vec<usize>> = Mutex::new(Vec::new());

unsafe fn slot(object: Object, offset: usize) -> *mut usize {
    object.byte_add(offset)
}

unsafe fn sized(object: Object, size: usize, name: &str) -> bool {
    let ok = !object.is_null() && *object == size;
    if !ok {
        let found = if object.is_null() { 0 } else { *object };
        eprintln!("[spotify-drag] {name} is {found} bytes, not {size}: left as it is");
    }
    ok
}

unsafe fn add_ref(object: Object) {
    transmute::<usize, unsafe extern "C" fn(Object)>(*slot(object, ADD_REF))(object)
}

unsafe fn release(object: Object) {
    if !object.is_null() {
        transmute::<usize, unsafe extern "C" fn(Object) -> c_int>(*slot(object, RELEASE))(object);
    }
}

unsafe fn next(name: &std::ffi::CStr) -> usize {
    libc::dlsym(libc::RTLD_NEXT, name.as_ptr() as *const c_char) as usize
}

static STARTS: OnceLock<PathBuf> = OnceLock::new();

extern "C" fn started() {
    if let Some(file) = STARTS.get() {
        let _ = fs::remove_file(file);
    }
}

/// Counts this start as failed until Spotify has run for ten seconds or quit.
fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        let info = unsafe { next(c"cef_version_info") };
        let Some(dir) = env::var_os("XDG_DATA_HOME").filter(|_| info != 0) else {
            return true;
        };
        let part = |i| unsafe { transmute::<usize, unsafe extern "C" fn(c_int) -> c_int>(info)(i) };
        let version = format!("{}.{}.{}", part(0), part(1), part(2));
        let file = STARTS.get_or_init(|| Path::new(&dir).join("spotify-drag-starts"));
        let failed = fs::read_to_string(file)
            .ok()
            .and_then(|text| text.strip_prefix(&version)?.trim().parse::<u32>().ok())
            .unwrap_or(0);
        if failed >= 2 {
            eprintln!("[spotify-drag] off: Spotify with CEF {version} stopped at its last {failed} starts");
            return false;
        }
        let _ = fs::write(file, format!("{version} {}", failed + 1));
        unsafe { libc::atexit(started) };
        thread::spawn(|| {
            thread::sleep(Duration::from_secs(10));
            started();
        });
        true
    })
}

unsafe fn rect(object: Object, offset: usize) -> Rect {
    transmute::<usize, unsafe extern "C" fn(Object) -> Rect>(*slot(object, offset))(object)
}

/// The columns of `window` that a menu button stands in. The window takes every
/// click in its drag areas, one on a button laid over them included.
unsafe fn button_columns(window: Object, bottom: c_int) -> Vec<Region> {
    let area = rect(window, CLIENT_AREA_IN_SCREEN);
    let mut buttons = BUTTONS.lock().unwrap();
    buttons.retain(|&button| {
        let button = button as Object;
        let valid = transmute::<usize, unsafe extern "C" fn(Object) -> c_int>(
            *slot(button, IS_VALID),
        )(button);
        if valid == 0 {
            release(button);
        }
        valid != 0
    });
    let columns = buttons.iter().map(|&button| {
        let button = rect(button as Object, BOUNDS_IN_SCREEN);
        Region { x: button.x - area.x, y: 0, width: button.width, height: bottom, draggable: 0 }
    });
    columns.collect()
}

/// Calls `act` with the view and the window that hold `browser`.
unsafe fn with_window(browser: Object, act: impl FnOnce(Object, Object)) {
    let find = next(c"cef_browser_view_get_for_browser");
    if browser.is_null() || find == 0 {
        return;
    }
    // CEF releases an object it is passed, so the call takes a reference of its own.
    add_ref(browser);
    let view = transmute::<usize, unsafe extern "C" fn(Object) -> Object>(find)(browser);
    if view.is_null() {
        return;
    }
    if sized(view, BROWSER_VIEW, "cef_browser_view_t") {
        let window = transmute::<usize, unsafe extern "C" fn(Object) -> Object>(
            *slot(view, GET_WINDOW),
        )(view);
        if !window.is_null() && sized(window, WINDOW, "cef_window_t") {
            act(view, window);
        }
        release(window);
    }
    release(view);
}

/// Gives the window the drag areas its page reports.
unsafe fn pass_on(view: Object, window: Object, count: usize, regions: *const Region) {
    let mut moved = Vec::with_capacity(count);
    for i in 0..count {
        let mut region = *regions.add(i);
        let mut point = [region.x, region.y];
        transmute::<usize, unsafe extern "C" fn(Object, *mut [c_int; 2]) -> c_int>(
            *slot(view, POINT_TO_WINDOW),
        )(view, &mut point);
        [region.x, region.y] = point;
        moved.push(region);
    }
    let bottom = moved.iter().map(|region| region.y + region.height).max();
    moved.extend(button_columns(window, bottom.unwrap_or(0)));
    transmute::<usize, unsafe extern "C" fn(Object, usize, *const Region)>(
        *slot(window, SET_REGIONS),
    )(window, moved.len(), moved.as_ptr());
}

unsafe fn is_maximised(window: Object) -> bool {
    transmute::<usize, unsafe extern "C" fn(Object) -> c_int>(*slot(window, IS_MAXIMISED))(window) != 0
}

/// Draws the window's buttons in `frame`, or brings the ones there up to date.
unsafe fn draw_buttons(window: Object, frame: Object) {
    if !sized(frame, FRAME, "cef_frame_t") {
        return;
    }
    let script = format!("({})({})", include_str!("buttons.js"), is_maximised(window));
    let script: Vec<u16> = script.encode_utf16().collect();
    let code = Text { start: script.as_ptr(), length: script.len(), free: 0 };
    let address = Text { start: std::ptr::null(), length: 0, free: 0 };
    transmute::<usize, unsafe extern "C" fn(Object, *const Text, *const Text, c_int)>(
        *slot(frame, RUN_SCRIPT),
    )(frame, &code, &address, 0);
}

unsafe extern "C" fn regions_changed(
    handler: Object,
    browser: Object,
    frame: Object,
    count: usize,
    regions: *const Region,
) {
    with_window(browser, |view, window| {
        pass_on(view, window, count, regions);
        draw_buttons(window, frame);
    });
    match CHANGED.load(Relaxed) {
        0 => {
            release(browser);
            release(frame);
        }
        original => transmute::<usize, RegionsChanged>(original)(handler, browser, frame, count, regions),
    }
}

/// Does what buttons.js asks for. False for a message that is not its.
unsafe fn from_button(browser: Object, message: *const Text) -> bool {
    if message.is_null() || (*message).start.is_null() {
        return false;
    }
    let message = std::slice::from_raw_parts((*message).start, (*message).length);
    let is = |text: &str| message.iter().copied().eq(text.encode_utf16());
    let call = |offset| {
        with_window(browser, |_, window| unsafe {
            transmute::<usize, unsafe extern "C" fn(Object)>(*slot(window, offset))(window)
        })
    };
    if is("spotify-drag minimise") {
        call(MINIMISE);
    } else if is("spotify-drag maximise") {
        with_window(browser, |_, window| {
            let change = if is_maximised(window) { RESTORE } else { MAXIMISE };
            transmute::<usize, unsafe extern "C" fn(Object)>(*slot(window, change))(window)
        });
    } else if is("spotify-drag close") {
        call(CLOSE);
    } else if is("spotify-drag resized") {
        if sized(browser, BROWSER, "cef_browser_t") {
            let frame = transmute::<usize, unsafe extern "C" fn(Object) -> Object>(
                *slot(browser, GET_MAIN_FRAME),
            )(browser);
            if !frame.is_null() {
                with_window(browser, |_, window| draw_buttons(window, frame));
            }
            release(frame);
        }
    } else {
        return false;
    }
    true
}

unsafe extern "C" fn console_message(
    handler: Object,
    browser: Object,
    level: c_int,
    message: *const Text,
    source: *const Text,
    line: c_int,
) -> c_int {
    let ours = from_button(browser, message);
    match MESSAGE.load(Relaxed) {
        original if original != 0 && !ours => {
            transmute::<usize, ConsoleMessage>(original)(handler, browser, level, message, source, line)
        }
        _ => {
            release(browser);
            ours as c_int
        }
    }
}

unsafe extern "C" fn keep(_: Object) {}
unsafe extern "C" fn never_freed(_: Object) -> c_int {
    0
}
unsafe extern "C" fn referenced(_: Object) -> c_int {
    1
}

#[repr(C)]
struct Handler {
    size: usize,
    add_ref: unsafe extern "C" fn(Object),
    release: unsafe extern "C" fn(Object) -> c_int,
    has_one_ref: unsafe extern "C" fn(Object) -> c_int,
    has_at_least_one_ref: unsafe extern "C" fn(Object) -> c_int,
    on_drag_enter: usize,
    regions_changed: RegionsChanged,
}

/// Stands in where Spotify has no display handler of its own.
#[repr(C)]
struct Display {
    size: usize,
    add_ref: unsafe extern "C" fn(Object),
    release: unsafe extern "C" fn(Object) -> c_int,
    has_one_ref: unsafe extern "C" fn(Object) -> c_int,
    has_at_least_one_ref: unsafe extern "C" fn(Object) -> c_int,
    before: [usize; 6],
    console_message: ConsoleMessage,
    after: [usize; 6],
}

static DISPLAY: Display = Display {
    size: DISPLAY_HANDLER,
    add_ref: keep,
    release: never_freed,
    has_one_ref: never_freed,
    has_at_least_one_ref: referenced,
    before: [0; 6],
    console_message,
    after: [0; 6],
};

unsafe extern "C" fn get_display_handler(client: Object) -> Object {
    let handler = match GET_DISPLAY.load(Relaxed) {
        0 => null_mut(),
        original => transmute::<usize, GetHandler>(original)(client),
    };
    if handler.is_null() {
        return &raw const DISPLAY as Object;
    }
    if sized(handler, DISPLAY_HANDLER, "cef_display_handler_t") {
        let message = slot(handler, CONSOLE_MESSAGE);
        if *message != console_message as *const () as usize {
            MESSAGE.store(*message, Relaxed);
            *message = console_message as *const () as usize;
        }
    }
    handler
}

/// Stands in where Spotify has no drag handler of its own.
static HANDLER: Handler = Handler {
    size: DRAG_HANDLER,
    add_ref: keep,
    release: never_freed,
    has_one_ref: never_freed,
    has_at_least_one_ref: referenced,
    on_drag_enter: 0,
    regions_changed,
};

unsafe extern "C" fn get_drag_handler(client: Object) -> Object {
    let handler = match GET_HANDLER.load(Relaxed) {
        0 => null_mut(),
        original => transmute::<usize, GetHandler>(original)(client),
    };
    if handler.is_null() {
        return &raw const HANDLER as Object;
    }
    if sized(handler, DRAG_HANDLER, "cef_drag_handler_t") {
        let changed = slot(handler, REGIONS_CHANGED);
        if *changed != regions_changed as *const () as usize {
            CHANGED.store(*changed, Relaxed);
            *changed = regions_changed as *const () as usize;
        }
    }
    handler
}

unsafe extern "C" fn is_frameless(_: Object, window: Object) -> c_int {
    release(window);
    1
}

#[no_mangle]
unsafe extern "C" fn cef_browser_view_create(
    client: Object,
    url: *const c_void,
    settings: *const c_void,
    extra: *mut c_void,
    context: *mut c_void,
    delegate: *mut c_void,
) -> *mut c_void {
    if enabled() && sized(client, CLIENT, "cef_client_t") {
        let get = slot(client, GET_DRAG_HANDLER);
        if *get != get_drag_handler as *const () as usize {
            GET_HANDLER.store(*get, Relaxed);
            *get = get_drag_handler as *const () as usize;
        }
        let get = slot(client, GET_DISPLAY_HANDLER);
        if *get != get_display_handler as *const () as usize {
            GET_DISPLAY.store(*get, Relaxed);
            *get = get_display_handler as *const () as usize;
        }
    }
    type Create = unsafe extern "C" fn(
        Object,
        *const c_void,
        *const c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
    ) -> *mut c_void;
    let create = next(c"cef_browser_view_create");
    transmute::<usize, Create>(create)(client, url, settings, extra, context, delegate)
}

#[no_mangle]
unsafe extern "C" fn cef_window_create_top_level(delegate: Object) -> *mut c_void {
    if enabled() && sized(delegate, WINDOW_DELEGATE, "cef_window_delegate_t") {
        *slot(delegate, IS_FRAMELESS) = is_frameless as *const () as usize;
    }
    let create = next(c"cef_window_create_top_level");
    transmute::<usize, unsafe extern "C" fn(Object) -> *mut c_void>(create)(delegate)
}

#[no_mangle]
unsafe extern "C" fn cef_menu_button_create(delegate: Object, text: *const c_void) -> Object {
    let create = next(c"cef_menu_button_create");
    let button =
        transmute::<usize, unsafe extern "C" fn(Object, *const c_void) -> Object>(create)(delegate, text);
    if enabled() && sized(button, MENU_BUTTON, "cef_menu_button_t") {
        add_ref(button);
        BUTTONS.lock().unwrap().push(button as usize);
    }
    button
}
