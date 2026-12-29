// SPDX-License-Identifier: AGPL-3.0-or-later
//! While someone is connected to this computer with RustDesk, leaves only the main screen on and
//! enlarges what it shows, and puts the screens back once they are gone.
//!
//! RustDesk asks the desktop portal for a picture right after it lets someone in, keeps that
//! picture until it quits, and gets all screens side by side in it when several are on. So this
//! reads in RustDesk's log that someone was let in and pauses RustDesk while the screens switch.
//!
//! Usage: rustdesk-one-screen [SCALE], 1.75 when left out.

mod rustdesk;
mod screens;

use rustdesk::{Event, Host, SERVICE};
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// How long someone has to connect again before the screens come back.
const GRACE: Duration = Duration::from_secs(30);
/// How long the portal gets to hear that the other screens are gone.
const SETTLE: Duration = Duration::from_millis(150);

struct Watcher {
    scale: f64,
    logs: PathBuf,
    /// The layout to put back. The file is there only while the screens are switched.
    saved: PathBuf,
    host: Option<Host>,
    /// When to put things in order, unless someone connects first.
    due: Option<Instant>,
}

impl Watcher {
    fn run(&mut self, stop: RawFd, changes: &mut File) {
        self.host = Host::find(&self.logs);
        if self.is_unused() {
            self.due = Some(Instant::now());
        }
        loop {
            let exited = self.host.as_ref().map_or(-1, |h| h.exited.as_raw_fd());
            let ready = wait([stop, changes.as_raw_fd(), exited], self.due);
            if ready[0] {
                break;
            }
            if ready[1] {
                _ = changes.read(&mut [0; 4096]);
            }
            if ready[2] {
                self.host = None;
                self.due = Some(Instant::now() + GRACE);
            }
            match &mut self.host {
                Some(host) => {
                    for event in host.events(&self.logs) {
                        self.handle(event);
                    }
                }
                None => self.host = Host::find(&self.logs),
            }
            if self.due.is_some_and(|due| due <= Instant::now()) {
                self.due = None;
                if self.is_unused() {
                    self.put_in_order(5);
                }
            }
        }
        if self.saved.exists() {
            self.put_back(2);
        }
    }

    fn is_unused(&self) -> bool {
        self.host.as_ref().is_none_or(|h| h.open.is_empty())
    }

    fn handle(&mut self, event: Event) {
        let Some(host) = &mut self.host else { return };
        host.note(&event);
        match event {
            Event::Opened(_) => {}
            Event::Viewing => {
                self.due = None;
                self.switch();
            }
            Event::Picture(..) => {
                if self.saved.exists() && !self.picture_fits() {
                    self.restart("got its picture before the screens had switched");
                }
            }
            Event::Closed(_) if self.is_unused() => self.due = Some(Instant::now() + GRACE),
            Event::Closed(_) => {}
        }
    }

    fn switch(&self) {
        let Some(host) = &self.host else { return };
        let start = Instant::now();
        host.pause();
        let switched = self.leave_one();
        if switched {
            sleep(SETTLE);
        }
        host.go_on();
        let took = start.elapsed().as_millis();
        if !switched {
            println!("could not switch the screens, tried for {took} ms");
        } else {
            println!("one screen at scale {}, after {took} ms", self.scale);
            if !self.picture_fits() {
                self.restart("still held a picture of another layout");
            }
        }
    }

    fn leave_one(&self) -> bool {
        let Some(now) = screens::read() else { return false };
        if screens::stands_alone(&now, self.scale) {
            return true;
        }
        if !self.saved.exists()
            && let Err(e) = screens::save(&self.saved, &now)
        {
            println!("could not save the layout: {e}");
            return false;
        }
        screens::leave_one(&now, self.scale)
    }

    /// Whether the picture RustDesk holds, if any, is one of the main screen at this scale. Another
    /// one would freeze as soon as a screen in it goes, or put the pointer in the wrong place.
    fn picture_fits(&self) -> bool {
        let Some(picture) = self.host.as_ref().and_then(|h| h.picture) else { return true };
        let Some(now) = screens::read() else { return true };
        let Some(main) = screens::main_of(&now) else { return true };
        let near = |a: f64, b: f64| (a - b / self.scale).abs() < 2.0;
        near(picture.0, main.width) && near(picture.1, main.height)
            || near(picture.0, main.height) && near(picture.1, main.width)
    }

    /// Once nobody is connected: puts the screens back, and has RustDesk start over when its
    /// picture would be of no use to the next one who connects.
    fn put_in_order(&self, tries: u32) {
        if self.saved.exists() {
            self.put_back(tries);
        }
        if !self.picture_fits() {
            if self.host.as_ref().is_some_and(Host::has_company) {
                println!("RustDesk holds a picture of another layout, but another window is open");
            } else {
                self.restart("held a picture of another layout");
            }
        }
    }

    fn put_back(&self, tries: u32) {
        let Some(saved) = screens::load(&self.saved) else {
            println!("no layout can be read from {}", self.saved.display());
            return;
        };
        for tried in 1..=tries {
            if screens::put_back(&saved) {
                println!("screens back as they were, asked {tried} times");
                _ = std::fs::remove_file(&self.saved);
                return;
            }
            sleep(Duration::from_secs(1));
        }
        println!("the screens are not back, asked {tries} times");
        tell("The screens did not come back after a RustDesk session. Click for their settings.");
    }

    fn restart(&self, why: &str) {
        println!("restarting RustDesk, which {why}");
        output_of("systemctl", &["--user", "--no-block", "restart", SERVICE]);
    }
}

/// What a command prints, or nothing when it fails or takes over 20 seconds. NVIDIA's driver can
/// hold KWin for about 10 seconds when a screen changes, and kscreen-doctor waits for KWin. The
/// command inherits the blocked SIGTERM of `end_signals`, so only SIGKILL ends it.
fn output_of(program: &str, args: &[&str]) -> Option<String> {
    let limit = ["-s", "KILL", "20", program];
    let out = Command::new("timeout").args(limit).args(args).output().ok()?;
    if !out.status.success() {
        println!("{program}: {}, {}", out.status, String::from_utf8_lossy(&out.stderr).trim());
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn tell(text: &str) {
    let args = ["-a", "rustdesk-one-screen", "-A", "default=Open", "RustDesk", text];
    let note = Command::new("notify-send").args(args).stdout(Stdio::piped()).spawn();
    std::thread::spawn(|| {
        let out = note.ok()?.wait_with_output().ok()?;
        let clicked = out.stdout.starts_with(b"default");
        clicked.then(|| Command::new("systemsettings").arg("kcm_kscreen").status())
    });
}

/// Waits until one of the files can be read or the time comes, and says which ones can.
fn wait(files: [RawFd; 3], due: Option<Instant>) -> [bool; 3] {
    let mut polled = files.map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    let left = due.map_or(-1, |due| {
        due.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000) as i32
    });
    unsafe { libc::poll(polled.as_mut_ptr(), 3, left) };
    polled.map(|p| p.revents != 0)
}

/// A file that can be read once the service manager asks this program to end.
fn end_signals() -> File {
    unsafe {
        let mut signals = std::mem::zeroed();
        libc::sigemptyset(&mut signals);
        libc::sigaddset(&mut signals, libc::SIGTERM);
        libc::sigaddset(&mut signals, libc::SIGINT);
        libc::sigprocmask(libc::SIG_BLOCK, &signals, std::ptr::null_mut());
        File::from_raw_fd(libc::signalfd(-1, &signals, libc::SFD_CLOEXEC))
    }
}

/// A file that can be read once a file in the folder is written to or made.
fn changes_in(folder: &std::path::Path) -> std::io::Result<File> {
    let name = std::ffi::CString::new(folder.as_os_str().as_bytes())?;
    unsafe {
        let inotify = File::from_raw_fd(libc::inotify_init1(libc::IN_CLOEXEC));
        let events = libc::IN_MODIFY | libc::IN_CREATE;
        if libc::inotify_add_watch(inotify.as_raw_fd(), name.as_ptr(), events) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(inotify)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scale = std::env::args().nth(1).map_or(Ok(1.75), |s| s.parse())?;
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
    let state = std::env::var_os("XDG_STATE_HOME").map_or(home.join(".local/state"), PathBuf::from);
    std::fs::create_dir_all(&state)?;
    let logs = home.join(".local/share/logs/RustDesk");
    std::fs::create_dir_all(&logs)?;

    let stop = end_signals();
    let mut changes = changes_in(&logs)?;
    let saved = state.join("rustdesk-one-screen.json");
    Watcher { scale, logs, saved, host: None, due: None }.run(stop.as_raw_fd(), &mut changes);
    Ok(())
}
