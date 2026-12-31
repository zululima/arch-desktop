// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tray icon that shows up when CPU, memory, GPU, disk or network is busy, with
//! the percentage. Its tooltip names the processes that use the most of each. A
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

use ksni::blocking::{Handle, TrayMethods};
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::Sampling;
use nvml_wrapper::enums::device::SampleValue;

/// Long enough that a burst of a second or two does not bring the icon up.
const TICK: Duration = Duration::from_secs(10);
const TOP: usize = 3;
/// Widths in tenths of a pixel in Plasma's default font, Noto Sans at 10 points.
/// Plasma wraps a tooltip's text at 3600 and cuts it off after eight lines.
const LINE: u32 = 3450;
const PADDED: u32 = 3540;
const NAME: u32 = 1500;
const BLANK: u32 = 34;
const DIGIT: u32 = 74;
/// The printable ASCII characters' widths, from the space on.
const WIDTHS: [u8; 95] = [
    34, 35, 53, 84, 74, 108, 95, 29, 39, 39, 72, 74, 35, 42, 35, 48, 74, 74, 74, 74, 74, 74, 74, 74,
    74, 74, 35, 35, 74, 74, 74, 56, 117, 83, 84, 79, 95, 72, 67, 95, 96, 44, 35, 80, 68, 118, 99,
    101, 79, 101, 81, 71, 75, 95, 78, 121, 76, 73, 74, 43, 48, 43, 74, 58, 36, 73, 80, 62, 80, 73,
    45, 80, 80, 33, 33, 69, 33, 121, 80, 79, 80, 80, 54, 62, 47, 80, 66, 102, 69, 66, 61, 49, 72,
    49, 74,
];
const MIB: f64 = 1024.0 * 1024.0;
/// Percentages from which a resource is busy and from which it is full, and how
/// far below them it stays so, which keeps the icon from coming and going.
const BUSY: u32 = 70;
const FULL: u32 = 90;
const SLACK: u32 = 10;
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

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
enum Level {
    Calm,
    Busy,
    Full,
}

impl Level {
    /// The level of a percentage, given the level at the last count.
    fn of(percent: u32, before: Level) -> Self {
        let reached = |level, limit| percent >= if before >= level { limit - SLACK } else { limit };
        if reached(Level::Full, FULL) {
            Level::Full
        } else if reached(Level::Busy, BUSY) {
            Level::Busy
        } else {
            Level::Calm
        }
    }

    /// Its color on the icon and, brighter, in the tooltip.
    fn colors(self) -> ([u8; 3], &'static str) {
        match self {
            Level::Full => ([0xc6, 0x28, 0x37], "#ff6b78"),
            Level::Busy => ([0xb3, 0x54, 0x00], "#ff9a3c"),
            Level::Calm => ([0x1c, 0x7a, 0x43], "#3ecf7a"),
        }
    }
}

struct Resource {
    name: &'static str,
    percent: Option<u32>,
    level: Level,
    rate: String,
}

impl Resource {
    fn new(name: &'static str, percent: Option<f64>, rate: String, before: Level) -> Self {
        let percent = percent.map(|p| p.clamp(0.0, 100.0).round() as u32);
        let level = percent.map_or(Level::Calm, |percent| Level::of(percent, before));
        Self { name, percent, level, rate }
    }

    /// Such as `CPU 24%` or `Disk 12%, 7.7 MiB/s`.
    fn title(&self) -> String {
        let percent = self.percent.map(|percent| format!("{percent}%"));
        let amounts: Vec<String> =
            percent.into_iter().chain(Some(self.rate.clone()).filter(|r| !r.is_empty())).collect();
        format!("{} {}", self.name, amounts.join(", "))
    }
}

/// What the icon shows: a resource's name, percentage and level.
type Peak = (&'static str, u32, Level);

struct Reading {
    peak: Option<Peak>,
    text: String,
}

struct Sampler {
    seen: HashMap<u32, Seen>,
    last: Option<Totals>,
    nvml: Option<Nvml>,
    gpu_at: u64,
    gpu_busy_at: u64,
    levels: HashMap<&'static str, Level>,
    traffic: Arc<Mutex<HashMap<u32, u64>>>,
}

impl Sampler {
    fn new() -> Self {
        let traffic = Arc::default();
        let counter = Arc::clone(&traffic);
        thread::spawn(move || count_traffic(&counter));
        Self {
            seen: HashMap::new(),
            last: None,
            nvml: Nvml::init().ok(),
            gpu_at: 0,
            gpu_busy_at: 0,
            levels: HashMap::new(),
            traffic,
        }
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
        let gpu = self.gpu(&mut usage);
        let previous = previous?;

        let share = |value: f64| format!("{value:.0}%");
        let rate = |bytes: u64| format!("{} MiB/s", mebibytes(bytes as f64 / seconds));
        let cpu = 100.0 * now.cpu_busy.saturating_sub(previous.cpu_busy) as f64 / cpu_all;
        let (memory, memory_all) = memory_used();
        let disk_busy = now.disk_busy.iter().filter_map(|(disk, busy)| {
            Some(busy.saturating_sub(*previous.disk_busy.get(disk)?) as f64 / seconds / 10.0)
        });
        let received = now.received.saturating_sub(previous.received);
        let sent = now.sent.saturating_sub(previous.sent);
        let link = received.max(sent) as f64 / seconds / now.link;

        let disk_rate = rate(now.disk.saturating_sub(previous.disk));
        let link = (now.link > 0.0).then_some(100.0 * link);

        let mut resource = |name, percent, rate| {
            let level = self.levels.entry(name).or_insert(Level::Calm);
            let resource = Resource::new(name, percent, rate, *level);
            *level = resource.level;
            resource
        };
        let cpu = resource("CPU", Some(cpu), String::new());
        let ram = resource("RAM", Some(100.0 * memory / memory_all), String::new());
        let gpu = gpu.map(|busy| resource("GPU", Some(busy), String::new()));
        let disk = resource("Disk", disk_busy.reduce(f64::max), disk_rate);
        let network = resource("Network", link, rate(received + sent));

        let of_memory = |value: f64| share(100.0 * value / memory_all);
        let mut rows = vec![
            tall_row(&cpu, &users(&usage, |u| u.cpu, 1.0, share, LINE)),
            tall_row(&ram, &users(&usage, |u| u.memory, 0.01 * memory_all, of_memory, LINE)),
        ];
        if let Some(gpu) = &gpu {
            rows.push(tall_row(gpu, &users(&usage, |u| u.gpu, 1.0, share, LINE)));
        }
        let least = 0.1 * MIB;
        rows.push(row(&disk, &users(&usage, |u| u.disk, least, mebibytes, room_after(&disk))));
        rows.push(row(&network, &users(&usage, |u| u.network, least, mebibytes, room_after(&network))));
        let resources: Vec<Resource> =
            [Some(cpu), Some(ram), gpu, Some(disk), Some(network)].into_iter().flatten().collect();
        Some(Reading { peak: busiest(&resources), text: rows.join("<br>") })
    }

    /// Adds each process's share of the NVIDIA card's time, and returns how
    /// busy the card has been since the last call.
    fn gpu(&mut self, usage: &mut HashMap<String, Usage>) -> Option<f64> {
        let device = self.nvml.as_ref()?.device_by_index(0).ok()?;
        let shares = device.samples(Sampling::GpuUtilization, self.gpu_busy_at).unwrap_or_default();
        self.gpu_busy_at = shares.iter().map(|s| s.timestamp).fold(self.gpu_busy_at, u64::max);
        let busy = if shares.is_empty() {
            f64::from(device.utilization_rates().ok()?.gpu)
        } else {
            shares.iter().map(|s| number(&s.value)).sum::<f64>() / shares.len() as f64
        };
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

fn number(value: &SampleValue) -> f64 {
    match *value {
        SampleValue::F64(value) => value,
        SampleValue::U32(value) => f64::from(value),
        SampleValue::U64(value) => value as f64,
        SampleValue::I64(value) => value as f64,
    }
}

/// The resource with the highest percentage of those that are not calm.
fn busiest(resources: &[Resource]) -> Option<Peak> {
    resources
        .iter()
        .filter(|resource| resource.level != Level::Calm)
        .filter_map(|resource| Some((resource.name, resource.percent?, resource.level)))
        .reduce(|most, next| if next.1 > most.1 { next } else { most })
}

/// A row of two lines, the title's and the processes'. Blanks make the title's
/// line the widest of the tooltip and always equally wide, so that the tooltip
/// keeps one size while its figures change.
fn tall_row(resource: &Resource, users: &str) -> String {
    // Plasma leaves out blanks that end a line, so digits no one sees end it,
    // as many as the percentage lacks and one more.
    let digits = resource.percent.unwrap_or(0).to_string().len();
    let hidden = "0".repeat(4 - digits);
    let title = resource.title();
    let used = bold_width(&title) + width(&hidden);
    let blanks = "&nbsp;".repeat((PADDED.saturating_sub(used) / BLANK) as usize);
    let users = if users.is_empty() { "&nbsp;" } else { users };
    format!("{}{blanks}<font color=\"#00000000\">{hidden}</font><br>{users}", colored(resource, &title))
}

/// A row of one line.
fn row(resource: &Resource, users: &str) -> String {
    if users.is_empty() {
        return colored(resource, &resource.title());
    }
    format!("{} {users}", colored(resource, &(resource.title() + ":")))
}

/// What a row of one line has left for the processes.
fn room_after(resource: &Resource) -> u32 {
    LINE.saturating_sub(bold_width(&(resource.title() + ": ")))
}

fn colored(resource: &Resource, title: &str) -> String {
    match resource.percent {
        Some(_) => format!("<font color=\"{}\"><b>{title}</b></font>", resource.level.colors().1),
        None => format!("<b>{title}</b>"),
    }
}

/// The processes that use the most of a resource, as many as fit in `room`.
fn users(
    usage: &HashMap<String, Usage>,
    value: impl Fn(&Usage) -> f64,
    least: f64,
    format: impl Fn(f64) -> String,
    room: u32,
) -> String {
    let mut users: Vec<_> =
        usage.iter().map(|(name, u)| (value(u), name)).filter(|(v, _)| *v >= least).collect();
    users.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let mut text = String::new();
    for (value, name) in users.into_iter().take(TOP) {
        let comma = if text.is_empty() { "" } else { ", " };
        let amount = format!(" {}", format(value));
        let left = room.saturating_sub(width(&text) + width(comma) + width(&amount));
        let short = shorten(name, NAME);
        if text.is_empty() {
            text = shorten(name, NAME.min(left)) + &amount;
        } else if width(&short) <= left {
            text += &(comma.to_string() + &short + &amount);
        } else {
            break;
        }
    }
    // Plasma draws the text as HTML.
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn width(text: &str) -> u32 {
    text.chars()
        .map(|c| (c as usize).checked_sub(32).and_then(|i| WIDTHS.get(i)).map_or(130, |w| u32::from(*w)))
        .sum()
}

/// Bold letters are up to a fifth wider, and digits as wide as others.
fn bold_width(text: &str) -> u32 {
    let digits = text.chars().filter(char::is_ascii_digit).count() as u32 * DIGIT;
    digits + (width(text) - digits) * 6 / 5
}

fn shorten(name: &str, room: u32) -> String {
    if width(name) <= room {
        return name.to_string();
    }
    let mut short = String::new();
    for c in name.chars() {
        if width(&short) + width(&c.to_string()) + width("...") > room {
            break;
        }
        short.push(c);
    }
    short + "..."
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
            && let Ok(device) = fs::canonicalize(format!("/sys/block/{name}/device"))
            && !on_usb(&device)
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

/// Whether a disk's place in /sys is behind a USB port. A USB stick is fully busy
/// for as long as anything is copied to it.
fn on_usb(device: &Path) -> bool {
    device.to_string_lossy().contains("/usb")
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
    peak: Peak,
    text: String,
}

fn heading(peak: Option<Peak>) -> String {
    match peak {
        Some((name, percent, _)) => format!("Busiest: {name} {percent}%"),
        None => "Nothing is busy".into(),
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
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let (name, percent, level) = self.peak;
        let name = if name == "Network" { "NET".into() } else { name.to_uppercase() };
        [1, 2, 3]
            .map(|scale| {
                let (side, data) = icon::draw(&name, percent, level.colors().0, scale);
                ksni::Icon { width: side as i32, height: side as i32, data }
            })
            .into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_name: GAUGE.into(),
            title: heading(Some(self.peak)),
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

/// Brings the icon up, changes it or takes it out of the tray. Plasma lists even
/// a passive icon behind the tray's arrow, so a calm PC has none at all.
fn show(shown: &mut Option<Handle<Icon>>, Reading { peak, text }: Reading) -> Result<(), String> {
    let Some(peak) = peak else {
        if let Some(handle) = shown.take() {
            handle.shutdown().wait();
        }
        return Ok(());
    };
    if let Some(handle) = shown {
        let updated = handle.update(|icon| *icon = Icon { peak, text });
        return updated.ok_or_else(|| "the icon has stopped".into());
    }
    // At login the tray itself may not be up yet.
    let icon = Icon { peak, text }.assume_sni_available(true).spawn();
    *shown = Some(icon.map_err(|error| error.to_string())?);
    Ok(())
}

/// The tooltip's text without its HTML tags and the blanks that fill its lines.
fn plain(text: &str) -> String {
    let line = |line: &str| {
        let shown = line.split("&nbsp;").next().unwrap_or("");
        let mut parts = shown.split('<');
        let first = parts.next().unwrap_or("").to_string();
        parts.fold(first, |all, part| all + part.split_once('>').map_or("", |(_, after)| after))
    };
    text.split("<br>").map(line).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

fn main() {
    let mut sampler = Sampler::new();
    if std::env::args().nth(1).as_deref() == Some("--print") {
        sampler.sample();
        thread::sleep(TICK);
        if let Some(Reading { peak, text }) = sampler.sample() {
            println!("{}\n{}", heading(peak), plain(&text));
        }
        return;
    }
    let mut shown = None;
    loop {
        if let Some(reading) = sampler.sample()
            && let Err(error) = show(&mut shown, reading)
        {
            eprintln!("resource-tray: {error}");
            exit(1);
        }
        thread::sleep(TICK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource(name: &'static str, percent: Option<f64>) -> Resource {
        Resource::new(name, percent, String::new(), Level::Calm)
    }

    #[test]
    fn programs_that_do_not_fit_are_left_out() {
        let mut usage = HashMap::new();
        for (name, disk) in [("a-program-with-quite-a-long-name", 124.0), ("b&b", 7.0), ("c", 0.5), ("d", 0.01)] {
            usage.insert(name.to_string(), Usage { disk: disk * MIB, ..Usage::default() });
        }
        let users = |room| users(&usage, |u| u.disk, 0.1 * MIB, mebibytes, room);
        assert_eq!(users(LINE), "a-program-with-quite-... 124, b&amp;b 7.0, c 0.5");
        assert_eq!(users(2000), "a-program-with-quite-... 124");
        assert_eq!(users(1000), "a-progra... 124");
        usage.clear();
        assert_eq!(super::users(&usage, |u| u.disk, 0.1, mebibytes, LINE), "");
    }

    #[test]
    fn no_line_is_wider_than_the_tooltip() {
        let mut usage = HashMap::new();
        for letter in ["W", "m", "i"] {
            let all = Usage { cpu: 100.0, disk: 12345.0 * MIB, ..Usage::default() };
            usage.insert(letter.repeat(60), all);
        }
        let share = |value: f64| format!("{value:.0}%");
        assert!(width(&users(&usage, |u| u.cpu, 1.0, share, LINE)) <= LINE);
        let network = Resource::new("Network", Some(100.0), "12345 MiB/s".into(), Level::Calm);
        let users = users(&usage, |u| u.disk, 0.1, mebibytes, room_after(&network));
        assert!(bold_width(&(network.title() + ": ")) + width(&users) <= LINE, "{users}");
    }

    #[test]
    fn a_title_line_is_as_wide_with_any_percentage() {
        let measure = |percent| {
            let row = tall_row(&resource("RAM", Some(percent)), "");
            let line = row.split("<br>").next().unwrap();
            let zeros = line.matches('0').count() - line.matches("#00000000").count() * 8;
            let blanks = line.matches("&nbsp;").count();
            // The percentage's own zeros count among its digits.
            let own = format!("{percent}").matches('0').count();
            (blanks, zeros - own + format!("{percent}").len())
        };
        assert_eq!(measure(7.0), measure(42.0));
        assert_eq!(measure(7.0), measure(100.0));
    }

    #[test]
    fn titles() {
        let title = |percent, rate: &str| Resource::new("Disk", percent, rate.into(), Level::Calm).title();
        assert_eq!(title(Some(12.4), "7.7 MiB/s"), "Disk 12%, 7.7 MiB/s");
        assert_eq!(title(Some(104.0), ""), "Disk 100%");
        assert_eq!(title(None, "7.7 MiB/s"), "Disk 7.7 MiB/s");
    }

    #[test]
    fn a_level_is_left_ten_points_below_where_it_began() {
        use Level::{Busy, Calm, Full};
        for (percent, before, level) in [
            (69, Calm, Calm), (70, Calm, Busy), (60, Busy, Busy), (59, Busy, Calm), (89, Busy, Busy),
            (90, Calm, Full), (80, Full, Full), (79, Full, Busy), (59, Full, Calm),
        ] {
            assert_eq!(Level::of(percent, before), level, "{percent} after {before:?}");
        }
    }

    #[test]
    fn the_icon_shows_the_busiest_and_nothing_green() {
        let peak = |cpu, ram, network| {
            busiest(&[resource("CPU", Some(cpu)), resource("RAM", Some(ram)), resource("Network", network)])
        };
        assert_eq!(peak(24.0, 69.0, Some(3.0)), None);
        assert_eq!(peak(24.0, 70.0, None), Some(("RAM", 70, Level::Busy)));
        assert_eq!(peak(95.0, 92.0, None), Some(("CPU", 95, Level::Full)));
        assert_eq!(peak(88.0, 61.0, Some(88.0)), Some(("CPU", 88, Level::Busy)));
    }

    #[test]
    fn only_disks_behind_a_usb_port_are_on_usb() {
        for (device, usb) in [
            ("/sys/devices/pci0000:00/0000:00:1b.0/0000:02:00.0/nvme/nvme1", false),
            ("/sys/devices/pci0000:00/0000:00:17.0/ata4/host3/target3:0:0/3:0:0:0", false),
            ("/sys/devices/pci0000:00/0000:00:14.0/usb1/1-10/1-10:1.0/host4/target4:0:0/4:0:0:0", true),
            ("/sys/devices/pci0000:00/0000:00:14.0/usb2/2-9/2-9.1/2-9.1:1.0/host5/target5:0:0/5:0:0:0", true),
        ] {
            assert_eq!(on_usb(Path::new(device)), usb, "{device}");
        }
    }

    #[test]
    fn printed_text_has_no_tags_or_padding() {
        let text = [tall_row(&resource("CPU", Some(7.0)), "a 5%, b&amp;b 2%"), tall_row(&resource("RAM", Some(100.0)), "")];
        assert_eq!(plain(&text.join("<br>")), "CPU 7%\na 5%, b&amp;b 2%\nRAM 100%");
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
