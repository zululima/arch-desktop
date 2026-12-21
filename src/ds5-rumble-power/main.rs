// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sets how strongly every connected DualSense rumbles, from 12.5% to 100% in steps of 12.5%.
//!
//! The power level is byte 36 of the output report's common part, behind valid flag 0x40 of
//! byte 1: 0 is full power and each step up to 7 takes 12.5% off. Its lower half is for the
//! rumble motors and its upper half for trigger effects, and both get the same step.

use std::ffi::{c_char, c_int, c_long};
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

const USAGE: &str = "\
Sets how strongly every connected DualSense rumbles, from 12.5% to 100% in steps of 12.5%.

`ds5-rumble-power 50` sets it once; the pad keeps it until it is switched off or unplugged.
`ds5-rumble-power hold 50 PID` keeps it on every DualSense, pads connected later included, while
process PID runs, then puts every pad back to 100%.
";
const DUALSENSE: [&str; 2] = ["0000054C:00000CE6", "0000054C:00000DF2"];

static STOP: AtomicBool = AtomicBool::new(false);
static SEQ: AtomicU8 = AtomicU8::new(0);

#[repr(C)]
struct Tm {
    fields: [c_int; 9],
    gmtoff: c_long,
    zone: *const c_char,
}

unsafe extern "C" {
    fn signal(signum: c_int, handler: extern "C" fn(c_int)) -> usize;
    fn time(t: *mut i64) -> i64;
    fn localtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm;
    fn strftime(s: *mut c_char, max: usize, format: *const c_char, tm: *const Tm) -> usize;
}

fn stamp() -> String {
    let mut tm = Tm { fields: [0; 9], gmtoff: 0, zone: std::ptr::null() };
    let mut buf = [0 as c_char; 32];
    let n = unsafe {
        let now = time(std::ptr::null_mut());
        localtime_r(&now, &mut tm);
        strftime(buf.as_mut_ptr(), buf.len(), c"%F %T".as_ptr(), &tm)
    };
    buf[..n].iter().map(|&c| c as u8 as char).collect()
}

fn pads() -> Vec<(String, bool)> {
    let Ok(dir) = fs::read_dir("/sys/class/hidraw") else { return Vec::new() };
    let mut names: Vec<String> =
        dir.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let uevent = fs::read_to_string(format!("/sys/class/hidraw/{name}/device/uevent")).ok()?;
            if !DUALSENSE.iter().any(|id| uevent.contains(id)) {
                return None;
            }
            let bus = uevent.split("HID_ID=").nth(1)?.get(..4)?;
            Some((format!("/dev/{name}"), bus == "0005"))
        })
        .collect()
}

fn step(percent: u32) -> u8 {
    ((100.0 - percent as f64) / 12.5).round().clamp(0.0, 7.0) as u8
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn report(bluetooth: bool, level: u8, seq: u8) -> Vec<u8> {
    let mut common = [0u8; 47];
    common[1] = 0x40;
    common[36] = level | level << 4;
    if bluetooth {
        let mut r = vec![0u8; 78];
        r[0] = 0x31;
        r[1] = seq << 4;
        r[2] = 0x10;
        r[3..50].copy_from_slice(&common);
        let mut signed = vec![0xa2];
        signed.extend_from_slice(&r[..74]);
        r[74..78].copy_from_slice(&crc32(&signed).to_le_bytes());
        r
    } else {
        let mut r = vec![0u8; 63];
        r[0] = 0x02;
        r[1..48].copy_from_slice(&common);
        r
    }
}

fn send(path: &str, bluetooth: bool, level: u8) -> io::Result<()> {
    let seq = if bluetooth { SEQ.fetch_add(1, Ordering::Relaxed) & 15 } else { 0 };
    let r = report(bluetooth, level, seq);
    let written = fs::OpenOptions::new().write(true).open(path)?.write(&r)?;
    if written == r.len() { Ok(()) } else { Err(io::Error::other("short write")) }
}

/// Sets every pad and logs each line not in `said` yet; returns how many pads took it.
fn set_all(level: u8, said: &mut Vec<String>) -> usize {
    let mut took = 0;
    for (path, bluetooth) in pads() {
        let line = match send(&path, bluetooth, level) {
            Ok(()) => {
                took += 1;
                let link = if bluetooth { "Bluetooth" } else { "USB" };
                format!("{path} ({link}) at {}%", 100.0 - 12.5 * level as f64)
            }
            Err(e) => format!("{path}: {e}"),
        };
        if !said.contains(&line) {
            let _ = writeln!(io::stdout(), "{} ds5-rumble-power: {line}", stamp());
            said.push(line);
        }
    }
    took
}

extern "C" fn on_signal(_: c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn hold(percent: u32, pid: u32) {
    for sig in [1, 2, 15] {
        unsafe { signal(sig, on_signal) };
    }
    let alive = || Path::new(&format!("/proc/{pid}")).exists();
    let level = step(percent);
    let mut said = Vec::new();
    while alive() && !STOP.load(Ordering::Relaxed) {
        set_all(level, &mut said);
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until && !STOP.load(Ordering::Relaxed) {
            sleep(Duration::from_millis(100));
        }
    }
    set_all(0, &mut Vec::new());
}

fn number(s: &str) -> Option<u32> {
    s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse().ok()).flatten()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [p] if number(p).is_some() => {
            if set_all(step(number(p).unwrap()), &mut Vec::new()) == 0 {
                if pads().is_empty() {
                    eprintln!("No DualSense found.");
                }
                return ExitCode::FAILURE;
            }
        }
        [h, p, pid] if h == "hold" && number(p).is_some() && number(pid).is_some() => {
            hold(number(p).unwrap(), number(pid).unwrap());
        }
        _ => {
            eprint!("{USAGE}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_to_step() {
        assert_eq!([100, 88, 75, 50, 13, 12, 0, 150].map(step), [0, 1, 2, 4, 7, 7, 7, 0]);
    }

    #[test]
    fn crc32_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn usb_report_sets_only_the_power_level() {
        let r = report(false, 4, 0);
        assert_eq!(r.len(), 63);
        assert_eq!((r[0], r[2], r[37]), (0x02, 0x40, 0x44));
        assert_eq!(r.iter().filter(|&&b| b != 0).count(), 3);
    }

    #[test]
    fn bluetooth_report_matches_the_python_version() {
        let r = report(true, 4, 3);
        assert_eq!(r.len(), 78);
        assert_eq!((r[0], r[1], r[2], r[4], r[39]), (0x31, 0x30, 0x10, 0x40, 0x44));
        assert_eq!(r[74..], [0x9e, 0x07, 0x13, 0xfe]);
    }
}
