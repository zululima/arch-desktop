// SPDX-License-Identifier: AGPL-3.0-or-later
//! The RustDesk process that takes connections, and what its log says about them.

use crate::output_of;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const SERVICE: &str = "rustdesk-server.service";

#[derive(Debug, PartialEq)]
pub enum Event {
    Opened(String),
    /// Someone was let in and is about to be shown the screen.
    Viewing,
    /// The size of the picture that the portal gave RustDesk.
    Picture(f64, f64),
    Closed { id: String, by_peer: bool },
}

pub fn event(line: &str) -> Option<Event> {
    if line.contains("src/server/connection.rs") {
        if line.contains("] peer info supported_encoding") {
            return Some(Event::Viewing);
        }
        let (id, what) = line.split_once("] #")?.1.split_once(' ')?;
        if what.starts_with("Connection opened") {
            return Some(Event::Opened(id.into()));
        }
        let why = what.strip_prefix("Connection closed: ")?;
        return Some(Event::Closed { id: id.into(), by_peer: why.trim_end() == "Peer close" });
    }
    let size = line.split_once("\"streams\"")?.1.split_once("\"size\": Variant([")?.1;
    let (width, height) = size.split_once(']')?.0.split_once(", ")?;
    Some(Event::Picture(width.parse().ok()?, height.parse().ok()?))
}

pub struct Host {
    pid: i32,
    pub exited: OwnedFd,
    log: File,
    unread: Vec<u8>,
    pub open: BTreeSet<String>,
    pub picture: Option<(f64, f64)>,
}

impl Host {
    /// Finds the process under the service that writes RustDesk's main log, and takes in what the
    /// log says so far.
    pub fn find(logs: &Path) -> Option<Self> {
        let service = output_of("systemctl", &["--user", "show", "-P", "MainPID", SERVICE])?;
        let service: i32 = service.trim().parse().ok().filter(|pid| *pid > 0)?;
        let (pid, log) = processes()
            .filter(|pid| name(*pid).as_deref() == Some("rustdesk") && is_under(*pid, service))
            .find_map(|pid| Some((pid, open_log(pid, logs)?)))?;
        let exited = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
        if exited < 0 {
            return None;
        }
        let exited = unsafe { OwnedFd::from_raw_fd(exited) };
        let log = File::open(log).ok()?;
        let mut host =
            Self { pid, exited, log, unread: vec![], open: BTreeSet::new(), picture: None };
        for event in host.read() {
            host.note(&event);
        }
        Some(host)
    }

    /// The events written since the last call. RustDesk starts a new log file at midnight, and a
    /// second copy of it renames this one's, so the file is looked up again each time.
    pub fn events(&mut self, logs: &Path) -> Vec<Event> {
        let mut events = self.read();
        if let Some(log) = open_log(self.pid, logs).and_then(|path| File::open(path).ok())
            && !same_file(&log, &self.log)
        {
            events.extend(self.read());
            self.log = log;
            events.extend(self.read());
        }
        events
    }

    pub fn note(&mut self, event: &Event) {
        match event {
            Event::Opened(id) => _ = self.open.insert(id.clone()),
            Event::Closed { id, .. } => _ = self.open.remove(id),
            Event::Picture(width, height) => self.picture = Some((*width, *height)),
            Event::Viewing => {}
        }
    }

    fn read(&mut self) -> Vec<Event> {
        _ = self.log.read_to_end(&mut self.unread);
        let Some(end) = self.unread.iter().rposition(|b| *b == b'\n') else { return vec![] };
        let lines: Vec<u8> = self.unread.drain(..=end).collect();
        String::from_utf8_lossy(&lines).lines().filter_map(event).collect()
    }

    pub fn pause(&self) {
        self.signal(libc::SIGSTOP);
    }

    pub fn go_on(&self) {
        self.signal(libc::SIGCONT);
    }

    fn signal(&self, signal: i32) {
        let none = std::ptr::null::<libc::siginfo_t>();
        unsafe {
            libc::syscall(libc::SYS_pidfd_send_signal, self.exited.as_raw_fd(), signal, none, 0)
        };
    }

    /// Whether another RustDesk window is open here, such as one that controls another computer. A
    /// restart of the service would close it.
    pub fn has_company(&self) -> bool {
        processes().filter(|pid| *pid != self.pid && name(*pid).as_deref() == Some("rustdesk")).any(
            |pid| {
                let line = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
                let mut args = line.split(|b| *b == 0).skip(1);
                !matches!(args.next(), Some(b"--tray" | b"--cm"))
            },
        )
    }
}

fn processes() -> impl Iterator<Item = i32> {
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|entry| entry.file_name().to_str()?.parse().ok())
}

fn name(pid: i32) -> Option<String> {
    Some(fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim_end().to_owned())
}

fn is_under(mut pid: i32, ancestor: i32) -> bool {
    while pid > 1 && pid != ancestor {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        // The name before the last parenthesis can hold spaces.
        let parent = stat.rsplit_once(") ").and_then(|(_, rest)| rest.split(' ').nth(1));
        pid = parent.and_then(|p| p.parse().ok()).unwrap_or(0);
    }
    pid == ancestor
}

fn open_log(pid: i32, logs: &Path) -> Option<PathBuf> {
    fs::read_dir(format!("/proc/{pid}/fd")).ok()?.flatten().map(|fd| fd.path()).find(|fd| {
        let file = fs::read_link(fd).unwrap_or_default();
        file.parent() == Some(logs) && file.extension().is_some_and(|e| e == "log")
    })
}

fn same_file(a: &File, b: &File) -> bool {
    match (a.metadata(), b.metadata()) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_lines_of_a_connection() {
        let at = "[2026-12-29 12:19:24.328668 +02:00]";
        let server = "[src/server/connection.rs:1602]";
        assert_eq!(
            event(&format!("{at} DEBUG {server} #1514 Connection opened from 192.0.2.7:50000.")),
            Some(Event::Opened("1514".into()))
        );
        assert_eq!(
            event(&format!("{at} INFO {server} peer info supported_encoding: Supported")),
            Some(Event::Viewing)
        );
        assert_eq!(
            event(&format!("{at} INFO {server} #1514 Connection closed: Peer close")),
            Some(Event::Closed { id: "1514".into(), by_peer: true })
        );
        assert_eq!(
            event(&format!("{at} INFO {server} #249 Connection closed: WebRTC send timeout")),
            Some(Event::Closed { id: "249".into(), by_peer: false })
        );
    }

    #[test]
    fn leaves_out_a_connection_to_another_computer() {
        let line = "[2026-12-13 13:16:07.091460 +02:00] INFO [src/client.rs:3759] peer info \
                    supported_encoding:SupportedEncoding { h264: true";
        assert_eq!(event(line), None);
    }

    #[test]
    fn reads_the_size_of_the_picture() {
        let line = "DEBUG [libs/scrap/src/wayland/pipewire.rs:915] Response from \
                    {\"streams\": Variant(InternalArray { data: [[183, {\"source_type\": \
                    Variant(1), \"size\": Variant([6400, 1440]), \"pipewire-serial\": \
                    Variant(605)}]]";
        assert_eq!(event(line), Some(Event::Picture(6400.0, 1440.0)));
    }
}
