// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tray icon that shows the busiest of CPU, memory, GPU, disk and network in
//! percent, and whose tooltip names the processes that use the most of each. A
//! click opens Plasma's System Monitor.

mod icon;

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio, exit};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ksni::blocking::TrayMethods;
use nvml_wrapper::Nvml;

const TICK: Duration = Duration::from_secs(3);
const TOP: usize = 3;
const NAME_LENGTH: usize = 22;
/// Letters that fit on one and on two lines of Plasma's tooltip, which cuts
/// the text off after eight lines.
const ONE_LINE: usize = 50;
const TWO_LINES: usize = 85;
const MIB: f64 = 1024.0 * 1024.0;
/// Percentages from which a resource is busy and from which it is full.
const BUSY: u32 = 70;
const FULL: u32 = 90;
/// Plasma's own per-process network counter, which has the capability to see packets.
const NETWORK_HELPER: &str = "/usr/lib/ksysguard/ksgrd_network_helper";
const GAUGE: &str = "speedometer-symbolic";

#[derive(Default)]
struct Usage {
    cpu: f64,
    memory: f64,
    gpu: f64,
    disk: f64,
    network: f64,
}

struct Seen {
    start: u64,
    comm: String,
    name: String,
    ticks: u64,
    io: u64,
}

#[derive(Clone)]
struct Totals {
    at: Instant,
    cpu_busy: u64,
    cpu_all: u64,
    disk: u64,
    /// Milliseconds each disk has spent working.
    disk_busy: HashMap<String, u64>,
    received: u64,
    sent: u64,
    /// Bytes a second the network cards can carry each way, 0 when none says,
    /// as on Wi-Fi.
    link: f64,
}

struct Resource {
    name: &'static str,
    percent: Option<u32>,
    rate: String,
}

impl Resource {
    fn new(name: &'static str, percent: Option<f64>, rate: String) -> Self {
        Self { name, percent: percent.map(|p| p.clamp(0.0, 100.0).round() as u32), rate }
    }

    /// Such as `CPU 24%` or `Disk 12%, 7.7 MiB/s`.
    fn title(&self) -> String {
        let percent = self.percent.map(|percent| format!("{percent}%"));
        let amounts: Vec<String> =
            percent.into_iter().chain(Some(self.rate.clone()).filter(|r| !r.is_empty())).collect();
        format!("{} {}", self.name, amounts.join(", "))
    }
}

/// What the icon shows: a resource's name and percentage.
type Peak = (&'static str, u32);

struct Reading {
    peak: Option<Peak>,
    text: String,
}

struct Sampler {
    seen: HashMap<u32, Seen>,
    last: Option<Totals>,
    nvml: Option<Nvml>,
    gpu_at: u64,
    traffic: Arc<Mutex<HashMap<u32, u64>>>,
}

impl Sampler {
    fn new() -> Self {
        let traffic = Arc::default();
        let counter = Arc::clone(&traffic);
        thread::spawn(move || count_traffic(&counter));
        Self { seen: HashMap::new(), last: None, nvml: Nvml::init().ok(), gpu_at: 0, traffic }
    }

    /// What the icon and the tooltip show, or nothing on the first call, which
    /// has no earlier sample to compare with.
    fn sample(&mut self) -> Option<Reading> {
        let now = totals();
        let previous = self.last.replace(now.clone());
        let cpu_all =
            previous.as_ref().map_or(1, |p| now.cpu_all.saturating_sub(p.cpu_all).max(1)) as f64;
        let seconds = previous.as_ref().map_or(1.0, |p| (now.at - p.at).as_secs_f64());
        let traffic = std::mem::take(&mut *self.traffic.lock().unwrap());
        let mut usage: HashMap<String, Usage> = HashMap::new();
        let mut seen = HashMap::new();

        for entry in fs::read_dir("/proc").ok()?.flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|name| name.parse().ok()) else {
                continue;
            };
            let Some((comm, ticks, start)) = read_stat(pid) else { continue };
            let io = read_io(pid);
            let known = self.seen.remove(&pid).filter(|p| p.start == start);
            // A process not seen before began after the last sample, so all it
            // has used counts.
            let (ticks_before, io_before) = known.as_ref().map_or((0, 0), |p| (p.ticks, p.io));
            let name = match known {
                Some(p) if p.comm == comm => p.name,
                _ => display_name(pid, &comm),
            };
            let used = usage.entry(name.clone()).or_default();
            used.cpu += 100.0 * ticks.saturating_sub(ticks_before) as f64 / cpu_all;
            used.disk += io.saturating_sub(io_before) as f64 / seconds;
            used.network += traffic.get(&pid).copied().unwrap_or(0) as f64 / seconds;
            used.memory += own_memory(pid);
            seen.insert(pid, Seen { start, comm, name, ticks, io });
        }
        self.seen = seen;
        let previous = previous?;

        let share = |value: f64| format!("{value:.0}%");
        let rate = |bytes: u64| format!("{} MiB/s", mebibytes(bytes as f64 / seconds));
        let cpu = 100.0 * now.cpu_busy.saturating_sub(previous.cpu_busy) as f64 / cpu_all;
        let (memory, memory_all) = memory_used();
        let gpu = self.gpu(&mut usage);
        let disk_busy = now.disk_busy.iter().filter_map(|(disk, busy)| {
            Some(busy.saturating_sub(*previous.disk_busy.get(disk)?) as f64 / seconds / 10.0)
        });
        let received = now.received.saturating_sub(previous.received);
        let sent = now.sent.saturating_sub(previous.sent);
        let link = received.max(sent) as f64 / seconds / now.link;

        let cpu = Resource::new("CPU", Some(cpu), String::new());
        let ram = Resource::new("RAM", Some(100.0 * memory / memory_all), String::new());
        let gpu = gpu.map(|busy| Resource::new("GPU", Some(f64::from(busy)), String::new()));
        let disk = rate(now.disk.saturating_sub(previous.disk));
        let disk = Resource::new("Disk", disk_busy.reduce(f64::max), disk);
        let link = (now.link > 0.0).then_some(100.0 * link);
        let network = Resource::new("Network", link, rate(received + sent));

        let of_memory = |value: f64| share(100.0 * value / memory_all);
        let mut lines = vec![
            line(&cpu, &usage, |u| u.cpu, 1.0, share, TWO_LINES),
            line(&ram, &usage, |u| u.memory, 0.01 * memory_all, of_memory, TWO_LINES),
        ];
        if let Some(gpu) = &gpu {
            lines.push(line(gpu, &usage, |u| u.gpu, 1.0, share, TWO_LINES));
        }
        lines.push(line(&disk, &usage, |u| u.disk, 0.1 * MIB, mebibytes, ONE_LINE));
        lines.push(line(&network, &usage, |u| u.network, 0.1 * MIB, mebibytes, ONE_LINE));
        let resources: Vec<Resource> =
            [Some(cpu), Some(ram), gpu, Some(disk), Some(network)].into_iter().flatten().collect();
        Some(Reading { peak: busiest(&resources), text: lines.join("<br>") })
    }

    /// Adds each process's share of the NVIDIA card's time, and returns how
    /// busy the card is.
    fn gpu(&mut self, usage: &mut HashMap<String, Usage>) -> Option<u32> {
        let device = self.nvml.as_ref()?.device_by_index(0).ok()?;
        let busy = device.utilization_rates().ok()?.gpu;
        // NVML reports no sample at all as an error.
        let samples = device.process_utilization_stats(self.gpu_at).unwrap_or_default();
        let mut latest: HashMap<u32, (u64, u32)> = HashMap::new();
        for sample in samples.iter().filter(|s| s.sm_util <= 100) {
            self.gpu_at = self.gpu_at.max(sample.timestamp);
            let kept = latest.entry(sample.pid).or_default();
            if sample.timestamp >= kept.0 {
                *kept = (sample.timestamp, sample.sm_util);
            }
        }
        for (pid, (_, share)) in latest {
            if let Some(process) = self.seen.get(&pid) {
                usage.entry(process.name.clone()).or_default().gpu += f64::from(share);
            }
        }
        Some(busy)
    }
}

/// The resource with the highest percentage. Memory counts only once it is
/// busy, since it slows nothing before it runs short.
fn busiest(resources: &[Resource]) -> Option<Peak> {
    resources
        .iter()
        .filter_map(|resource| Some((resource.name, resource.percent?)))
        .filter(|(name, percent)| *name != "RAM" || *percent >= BUSY)
        .reduce(|most, next| if next.1 > most.1 { next } else { most })
}

/// The color a percentage has on the icon and, brighter, in the tooltip.
fn colors(percent: u32) -> ([u8; 3], &'static str) {
    match percent {
        FULL.. => ([0xc6, 0x28, 0x37], "#ff6b78"),
        BUSY.. => ([0xb3, 0x54, 0x00], "#ff9a3c"),
        _ => ([0x1c, 0x7a, 0x43], "#3ecf7a"),
    }
}

/// One resource's line: its name and the processes that use the most of it, as
/// many as `room` letters hold.
fn line(
    resource: &Resource,
    usage: &HashMap<String, Usage>,
    value: impl Fn(&Usage) -> f64,
    least: f64,
    format: impl Fn(f64) -> String,
    room: usize,
) -> String {
    let mut users: Vec<_> =
        usage.iter().map(|(name, u)| (value(u), name)).filter(|(v, _)| *v >= least).collect();
    users.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let title = resource.title();
    let mut text = String::new();
    for (value, name) in users.into_iter().take(TOP) {
        let next = format!(" {} {},", shorten(name), format(value));
        if !text.is_empty() && title.len() + text.chars().count() + next.chars().count() > room {
            break;
        }
        text += &next;
    }
    // Plasma draws the text as HTML.
    let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (title, text) = match text.strip_suffix(',') {
        Some(text) => (format!("<b>{title}:</b>"), text),
        None => (format!("<b>{title}</b>"), ""),
    };
    match resource.percent {
        Some(percent) => format!("<font color=\"{}\">{title}</font>{text}", colors(percent).1),
        None => title + text,
    }
}

fn shorten(name: &str) -> String {
    if name.chars().count() <= NAME_LENGTH {
        return name.to_string();
    }
    name.chars().take(NAME_LENGTH - 3).chain("...".chars()).collect()
}

fn mebibytes(value: f64) -> String {
    let value = value / MIB;
    if value >= 10.0 { format!("{value:.0}") } else { format!("{value:.1}") }
}

fn read(path: &str) -> String {
    fs::read(path).map(|data| String::from_utf8_lossy(&data).into_owned()).unwrap_or_default()
}

/// The number after `key` in a /proc file of `key: value` lines.
fn field(text: &str, key: &str) -> u64 {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

/// A process's short name, the CPU ticks it has used and when it started.
fn read_stat(pid: u32) -> Option<(String, u64, u64)> {
    let stat = read(&format!("/proc/{pid}/stat"));
    // The name can hold spaces and brackets, so it ends at the last bracket.
    let (head, tail) = stat.rsplit_once(')')?;
    let comm = head.split_once('(')?.1.to_string();
    let fields: Vec<&str> = tail.split_whitespace().collect();
    let number = |index: usize| fields.get(index)?.parse::<u64>().ok();
    Some((comm, number(11)? + number(12)?, number(19)?))
}

/// Bytes read from and written to disks. Other users' processes keep theirs secret.
fn read_io(pid: u32) -> u64 {
    let io = read(&format!("/proc/{pid}/io"));
    field(&io, "read_bytes:") + field(&io, "write_bytes:")
}

/// Bytes only this process holds, in memory or swap, which stopping it frees.
fn own_memory(pid: u32) -> f64 {
    let status = read(&format!("/proc/{pid}/status"));
    (field(&status, "RssAnon:") + field(&status, "VmSwap:")) as f64 * 1024.0
}

/// Bytes of memory in use, and all there is.
fn memory_used() -> (f64, f64) {
    let memory = read("/proc/meminfo");
    let total = field(&memory, "MemTotal:").max(1);
    let used = total.saturating_sub(field(&memory, "MemAvailable:"));
    (used as f64 * 1024.0, total as f64 * 1024.0)
}

fn totals() -> Totals {
    let stat = read("/proc/stat");
    let cpu: Vec<u64> = stat
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|value| value.parse().ok())
        .collect();
    let cpu_all = cpu.iter().sum();
    let idle: u64 = cpu.iter().skip(3).take(2).sum();

    // Only real hardware: partitions, zram, VPN tunnels and bridges would
    // count the same bytes again.
    let mut now = Totals {
        at: Instant::now(),
        cpu_busy: cpu_all - idle,
        cpu_all,
        disk: 0,
        disk_busy: HashMap::new(),
        received: 0,
        sent: 0,
        link: 0.0,
    };
    for line in read("/proc/diskstats").lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let number = |index: usize| fields.get(index)?.parse::<u64>().ok();
        if let (Some(name), Some(read), Some(written), Some(busy)) =
            (fields.get(2), number(5), number(9), number(12))
            && Path::new(&format!("/sys/block/{name}/device")).exists()
        {
            now.disk += (read + written) * 512;
            now.disk_busy.insert(name.to_string(), busy);
        }
    }
    for line in read("/proc/net/dev").lines() {
        let Some((name, counts)) = line.split_once(':') else { continue };
        let card = format!("/sys/class/net/{}", name.trim());
        let counts: Vec<u64> = counts.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        if let (Some(received), Some(sent)) = (counts.first(), counts.get(8))
            && Path::new(&format!("{card}/device")).exists()
        {
            now.received += received;
            now.sent += sent;
            // In megabits, and -1 or no answer when the card has no link.
            let speed = read(&format!("{card}/speed")).trim().parse().unwrap_or(0.0);
            now.link += f64::max(speed, 0.0) * 1e6 / 8.0;
        }
    }
    now
}

fn display_name(pid: u32, comm: &str) -> String {
    let command = read(&format!("/proc/{pid}/cmdline"));
    let args: Vec<&str> = command.split('\0').collect();
    let exe = fs::read_link(format!("/proc/{pid}/exe"))
        .map(|path| path.to_string_lossy().trim_end_matches(" (deleted)").to_string())
        .unwrap_or_default();
    name_of(comm, &exe, &args)
}

/// The name the user knows a program by: a Windows program's own name instead
/// of Wine's, and a script's instead of its interpreter's.
fn name_of(comm: &str, exe: &str, args: &[&str]) -> String {
    let base = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or("").to_string();
    let first = args.first().copied().unwrap_or("");
    if first.is_empty() {
        let kind = comm.split(['/', ':']).next().unwrap_or(comm);
        return if exe.is_empty() { format!("kernel {kind}") } else { base(exe) };
    }
    if first.contains('\\') || first.to_lowercase().ends_with(".exe") {
        let name = base(first);
        let bare = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE"));
        return bare.unwrap_or(&name).to_string();
    }
    let mut name = base(exe);
    // Other users' programs hide their path, and Claude Code's program file is
    // named after its version alone.
    if !name.contains(char::is_alphabetic) {
        name = base(first.split([' ', ':']).next().unwrap_or(first));
    }
    let interpreters = ["python", "bash", "sh", "zsh", "node", "perl", "ruby", "electron", "java"];
    let kind = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    if interpreters.contains(&kind)
        && let Some(script) = script_of(&args[1..])
    {
        return script;
    }
    if name.is_empty() { comm.to_string() } else { name }
}

fn script_of(args: &[&str]) -> Option<String> {
    let mut rest = args.iter().skip_while(|arg| arg.starts_with('-') && !["-c", "-e", "-m"].contains(arg));
    let script = match *rest.next()? {
        "-c" | "-e" => return None,
        "-m" => return rest.next().map(|module| module.to_string()),
        script => script,
    };
    // Such as /usr/lib/<program>/resources/app.asar and <program>/dist/index.js.
    let generic = ["app", "resources", "dist", "build", "src", "bin", "lib", "index", "main", "cli"];
    script
        .rsplit('/')
        .map(|part| part.split_once('.').map_or(part, |(stem, _)| stem))
        .find(|part| !part.is_empty() && !generic.contains(part))
        .map(str::to_string)
}

/// Adds up the bytes each process sends and receives, as the helper prints
/// them once a second: 09:54:48|PID|48407|IN|204|OUT|204
fn count_traffic(traffic: &Mutex<HashMap<u32, u64>>) {
    loop {
        let helper =
            Command::new(NETWORK_HELPER).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        if let Ok(mut helper) = helper {
            let output = helper.stdout.take().into_iter().flat_map(|out| BufReader::new(out).lines());
            for line in output.map_while(Result::ok) {
                let parts: Vec<&str> = line.split('|').collect();
                if let [_, "PID", pid, "IN", received, "OUT", sent] = parts[..]
                    && let (Ok(pid), Ok(received), Ok(sent)) =
                        (pid.parse(), received.parse::<u64>(), sent.parse::<u64>())
                {
                    *traffic.lock().unwrap().entry(pid).or_default() += received + sent;
                }
            }
            let _ = helper.wait();
        }
        thread::sleep(Duration::from_secs(60));
    }
}

struct Icon {
    peak: Option<Peak>,
    text: String,
}

impl Icon {
    fn heading(&self) -> String {
        self.peak.map_or("Measuring...".into(), |(name, percent)| format!("Busiest: {name} {percent}%"))
    }
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        "resource-tray".into()
    }
    fn title(&self) -> String {
        "Resource use".into()
    }
    fn category(&self) -> ksni::Category {
        ksni::Category::Hardware
    }
    // A name would win over the drawn icon.
    fn icon_name(&self) -> String {
        if self.peak.is_some() { String::new() } else { GAUGE.into() }
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let Some((name, percent)) = self.peak else { return Vec::new() };
        let name = if name == "Network" { "NET".into() } else { name.to_uppercase() };
        [1, 2, 3]
            .map(|scale| {
                let (side, data) = icon::draw(&name, percent, colors(percent).0, scale);
                ksni::Icon { width: side as i32, height: side as i32, data }
            })
            .into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_name: GAUGE.into(),
            title: self.heading(),
            description: self.text.clone(),
            ..Default::default()
        }
    }
    fn activate(&mut self, _x: i32, _y: i32, token: Option<String>) {
        let mut monitor = Command::new("plasma-systemmonitor");
        if let Some(token) = token {
            monitor.env("XDG_ACTIVATION_TOKEN", token);
        }
        if let Ok(mut monitor) = monitor.spawn() {
            thread::spawn(move || monitor.wait());
        }
    }
}

/// The tooltip's text without its HTML tags.
fn plain(text: &str) -> String {
    let text = text.replace("<br>", "\n");
    let mut parts = text.split('<');
    let first = parts.next().unwrap_or("").to_string();
    parts.fold(first, |all, part| all + part.split_once('>').map_or("", |(_, after)| after))
}

fn main() {
    let mut sampler = Sampler::new();
    if std::env::args().nth(1).as_deref() == Some("--print") {
        sampler.sample();
        thread::sleep(TICK);
        if let Some(Reading { peak, text }) = sampler.sample() {
            println!("{}\n{}", Icon { peak, text: String::new() }.heading(), plain(&text));
        }
        return;
    }
    let icon = Icon { peak: None, text: String::new() };
    // At login the tray itself may not be up yet.
    let handle = icon.assume_sni_available(true).spawn().unwrap_or_else(|error| {
        eprintln!("resource-tray: {error}");
        exit(1);
    });
    loop {
        if let Some(Reading { peak, text }) = sampler.sample() {
            let shown = handle.update(|icon| {
                icon.peak = peak;
                icon.text = text;
            });
            if shown.is_none() {
                exit(1);
            }
        }
        thread::sleep(TICK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_leaves_out_what_does_not_fit() {
        let mut usage = HashMap::new();
        for (name, disk) in [("a-program-with-a-long-name", 124.0), ("b&b", 7.0), ("c", 0.5), ("d", 0.01)] {
            usage.insert(name.to_string(), Usage { disk: disk * MIB, ..Usage::default() });
        }
        let disk = |percent| Resource::new("Disk", percent, String::new());
        let line = |room| plain(&line(&disk(Some(7.0)), &usage, |u| u.disk, 0.1 * MIB, mebibytes, room));
        assert_eq!(line(53), "Disk 7%: a-program-with-a-lo... 124, b&amp;b 7.0, c 0.5");
        assert_eq!(line(44), "Disk 7%: a-program-with-a-lo... 124, b&amp;b 7.0");
        assert_eq!(line(43), "Disk 7%: a-program-with-a-lo... 124");
        let none = HashMap::new();
        let idle = |percent| super::line(&disk(percent), &none, |u| u.disk, 0.1, mebibytes, 50);
        assert_eq!(idle(Some(95.4)), "<font color=\"#ff6b78\"><b>Disk 95%</b></font>");
    }

    #[test]
    fn titles() {
        let title = |percent, rate: &str| Resource::new("Disk", percent, rate.into()).title();
        assert_eq!(title(Some(12.4), "7.7 MiB/s"), "Disk 12%, 7.7 MiB/s");
        assert_eq!(title(Some(104.0), ""), "Disk 100%");
        assert_eq!(title(None, "7.7 MiB/s"), "Disk 7.7 MiB/s");
    }

    #[test]
    fn the_icon_shows_the_busiest() {
        let peak = |cpu, ram, network| {
            busiest(&[
                Resource::new("CPU", Some(cpu), String::new()),
                Resource::new("RAM", Some(ram), String::new()),
                Resource::new("Network", network, String::new()),
            ])
        };
        assert_eq!(peak(24.0, 61.0, Some(3.0)), Some(("CPU", 24)));
        assert_eq!(peak(24.0, 70.0, None), Some(("RAM", 70)));
        assert_eq!(peak(95.0, 92.0, None), Some(("CPU", 95)));
        assert_eq!(peak(24.0, 61.0, Some(24.0)), Some(("CPU", 24)));
        assert_eq!(peak(24.0, 61.0, Some(88.0)), Some(("Network", 88)));
    }

    #[test]
    fn names() {
        for (comm, exe, args, name) in [
            ("Isolated Web Co", "/usr/lib/firefox/firefox", "/usr/lib/firefox/firefox|-contentproc", "firefox"),
            ("plutonium-boots", "/x/bin/wine-preloader", "C:\\Local\\bin\\plutonium-win32.exe|t6zm", "plutonium-win32"),
            ("steam-shader-tr", "/usr/bin/python3.14", "/usr/bin/python3|/home/a/bin/steam-shader-tray|", "steam-shader-tray"),
            ("python3", "/usr/bin/python3.14", "python3|-u|-m|http.server|8000", "http.server"),
            ("bash", "/usr/bin/bash", "/bin/bash|-c|make all", "bash"),
            ("bash", "/usr/bin/bash", "-bash|", "bash"),
            ("electron", "/usr/lib/electron39/electron", "electron|/usr/lib/notes/resources/app.asar", "notes"),
            ("claude", "/home/a/.local/share/claude/versions/2.1.358", "claude|--resume", "claude"),
            ("snapperd", "", "/usr/sbin/snapperd|", "snapperd"),
            ("kworker/u48:3-events", "", "", "kernel kworker"),
        ] {
            assert_eq!(name_of(comm, exe, &args.split('|').collect::<Vec<_>>()), name);
        }
    }
}
