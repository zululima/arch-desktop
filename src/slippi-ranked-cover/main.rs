// SPDX-License-Identifier: AGPL-3.0-or-later
//! Writes the dates of Slippi's next free ranked day on the covers and the page of every Slippi
//! shortcut in Steam, from a copy of each picture it keeps in ~/.local/state/slippi-ranked-cover.

use jiff::{Timestamp, tz::TimeZone};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

type Res<T> = Result<T, String>;

/// FREE_ACCESS_OFFSET_FROM in ranked_day_status.tsx of Slippi Launcher v2.15.2: 2024-04-15 08:00
/// UTC. Ranked is free for a day from then, and again every fourth day.
const FIRST: i64 = 1_713_168_000;
const DAY: i64 = 86_400;

/// Kept in each drawn picture's comment, so one without it is one the person chose.
const MARK: &str = concat!("slippi-ranked-cover ", env!("CARGO_PKG_VERSION"));
const MARK_ANY: &[u8] = b"slippi-ranked-cover ";

/// The free day that runs at `now`, or else the next one.
fn free_day(now: i64) -> (i64, i64) {
    let mut start = FIRST + (now - FIRST).div_euclid(4 * DAY) * 4 * DAY;
    if now >= start + DAY {
        start += 4 * DAY;
    }
    (start, start + DAY)
}

fn lines(now: i64, tz: &TimeZone) -> [String; 2] {
    let (start, end) = free_day(now);
    let show = |second: i64, format: &str| {
        let time = Timestamp::from_second(second).expect("a date jiff knows");
        time.to_zoned_datetime(tz.clone()).strftime(format).to_string().to_uppercase()
    };
    [show(start, "%a %-d %b %H:%M"), show(end, "to %a %H:%M")]
}

fn text(b: &[u8], at: &mut usize) -> Option<String> {
    let len = b.get(*at..)?.iter().position(|&c| c == 0)?;
    let s = String::from_utf8_lossy(&b[*at..*at + len]).into_owned();
    *at += len + 1;
    Some(s)
}

/// The app IDs of the shortcuts in a shortcuts.vdf whose program is a Slippi one. None when the
/// file is not whole.
fn slippi_ids(b: &[u8]) -> Option<Vec<u32>> {
    let (mut at, mut depth, mut id, mut slippi, mut ids) = (0, 0, 0, false, vec![]);
    loop {
        let kind = *b.get(at)?;
        at += 1;
        if kind == 8 {
            // The file ends one level above its "shortcuts" map, each shortcut is two below.
            if depth == 2 && slippi && id != 0 {
                ids.push(id);
            }
            if depth == 0 {
                return Some(ids);
            }
            depth -= 1;
            continue;
        }
        let key = text(b, &mut at)?.to_lowercase();
        match kind {
            0 => {
                depth += 1;
                if depth == 2 {
                    (id, slippi) = (0, false);
                }
            }
            1 => {
                let value = text(b, &mut at)?;
                if depth == 2 && key == "exe" {
                    let program = value.trim_matches('"').rsplit('/').next()?.to_lowercase();
                    slippi = program.starts_with("slippi");
                }
            }
            2 => {
                let value = u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?);
                at += 4;
                if depth == 2 && key == "appid" {
                    id = value;
                }
            }
            7 => at += 8,
            _ => return None,
        }
    }
}

fn run(program: &str, args: &[String]) -> Res<String> {
    let out = Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The arguments that draw `day` on `from`: three lines under a portrait cover, one under a wide
/// one, which moves up so that its title stays in view, and three in a box on a page's picture.
fn drawing(from: &Path, to: &Path, mark: &str, day: &[String; 2], font: &str) -> Res<Vec<String>> {
    let from = from.display().to_string();
    let size = run("magick", &["identify".into(), "-format".into(), "%w %h".into(), from.clone()])?;
    let (w, h) = size
        .split_once(' ')
        .and_then(|(w, h)| Some((w.parse::<f64>().ok()?, h.parse::<f64>().ok()?)))
        .ok_or(format!("{from}: no size in {size:?}"))?;
    let (green, white) = ("#5ee06a", "white");
    let band = |high: f64| format!("rectangle 0,{:.0} {w},{h}", h - high);
    let (up, shape, gravity, texts) = if h > w {
        // Steam's library puts the day a game was last played on the bottom of its portrait cover.
        let texts = vec![
            (0.112 * w, 0.0, 0.293 * w, green, "RANKED FREE".to_string()),
            (0.088 * w, 0.0, 0.190 * w, white, day[0].clone()),
            (0.088 * w, 0.0, 0.090 * w, white, day[1].clone()),
        ];
        (0.0, band(0.440 * w), "south", texts)
    } else if w < 2.5 * h {
        let texts = vec![
            (0.040 * w, 0.022 * w, 0.013 * w, green, "RANKED FREE".to_string()),
            (0.040 * w, 0.322 * w, 0.013 * w, white, day.join(" ")),
        ];
        (0.047 * w, band(0.079 * w), "southwest", texts)
    } else {
        // A game's page puts the logo at the bottom left and cuts more off the picture's sides or
        // off its top and bottom as the window changes. The box stands in the part that stays.
        let texts = vec![
            (0.0262 * w, 0.304 * w, 0.0808 * w, green, "RANKED FREE".to_string()),
            (0.0207 * w, 0.304 * w, 0.1142 * w, white, day[0].clone()),
            (0.0207 * w, 0.304 * w, 0.1396 * w, white, day[1].clone()),
        ];
        let [left, top, right, bottom, round] = [0.704, 0.0717, 0.904, 0.165, 0.007].map(|n| n * w);
        let shape = format!(
            "roundrectangle {left:.0},{top:.0} {right:.0},{bottom:.0} {round:.0},{round:.0}"
        );
        (0.0, shape, "north", texts)
    };
    let mut args: Vec<String> = vec![from, "-roll".into(), format!("+0-{up:.0}")];
    args.extend(["-fill", "#101418", "-draw"].map(String::from));
    args.push(shape);
    args.extend(["-font", font, "-gravity", gravity].map(String::from));
    for (points, x, y, colour, words) in texts {
        args.extend(["-fill".into(), colour.into(), "-pointsize".into(), format!("{points:.1}")]);
        args.extend(["-annotate".into(), format!("+{x:.0}+{y:.0}"), words]);
    }
    args.extend(["-set", "comment", mark, "-quality", "95"].map(String::from));
    args.push(to.display().to_string());
    Ok(args)
}

fn has(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|w| w == part)
}

fn draw(cover: &Path, kept: &Path, day: &[String; 2], font: &str) -> Res<()> {
    let at = |e: std::io::Error| format!("{}: {e}", cover.display());
    let mark = format!("{MARK}: {};", day.join(" "));
    let now = fs::read(cover).map_err(at)?;
    if has(&now, mark.as_bytes()) {
        return Ok(());
    }
    if !has(&now, MARK_ANY) {
        fs::create_dir_all(kept.parent().ok_or("no folder for the copies")?).map_err(at)?;
        fs::write(kept, &now).map_err(at)?;
    } else if !kept.exists() {
        return Err(format!("{}: its copy without dates is gone, so it stays", cover.display()));
    }
    let new = cover.with_file_name(format!(
        "slippi-ranked-cover-new.{}",
        cover.extension().and_then(|e| e.to_str()).unwrap_or("png")
    ));
    let done = drawing(kept, &new, &mark, day, font)
        .and_then(|args| run("magick", &args))
        .and_then(|_| fs::read(&new).map_err(at))
        .and_then(|b| has(&b, mark.as_bytes()).then_some(()).ok_or("magick kept no comment".into()))
        .and_then(|_| fs::rename(&new, cover).map_err(at));
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done?;
    println!("{}: {}", cover.display(), day.join(" "));
    Ok(())
}

fn all() -> Res<()> {
    let home = PathBuf::from(env::var_os("HOME").ok_or("HOME is not set")?);
    let users = home.join(".local/share/Steam/userdata");
    let state = home.join(".local/state/slippi-ranked-cover");
    let day = lines(Timestamp::now().as_second(), &TimeZone::system());
    let font = run("fc-match", &["-f".into(), "%{file}".into(), "Noto Sans:bold".into()])?;
    let (mut covers, mut wrong) = (0, vec![]);
    for user in fs::read_dir(&users).map_err(|e| format!("{}: {e}", users.display()))?.flatten() {
        let config = user.path().join("config");
        let list = config.join("shortcuts.vdf");
        let Ok(bytes) = fs::read(&list) else { continue };
        let Some(ids) = slippi_ids(&bytes) else {
            wrong.push(format!("{}: not a whole list of shortcuts", list.display()));
            continue;
        };
        for name in ids.iter().flat_map(|id| ["p", "", "_hero"].map(|end| format!("{id}{end}"))) {
            // Steam shows the jpg when a cover has both.
            let files = ["jpg", "png"].map(|kind| config.join(format!("grid/{name}.{kind}")));
            let Some(cover) = files.into_iter().find(|f| f.exists()) else { continue };
            covers += 1;
            let kept = state.join(cover.strip_prefix(&users).map_err(|e| e.to_string())?);
            if let Err(e) = draw(&cover, &kept, &day, &font) {
                wrong.push(e);
            }
        }
    }
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    if covers == 0 {
        println!("No Slippi shortcut with a picture of its own in {}", users.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    match all() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: &str) -> [String; 2] {
        let now: Timestamp = time.parse().unwrap();
        lines(now.as_second(), &TimeZone::get("Europe/Helsinki").unwrap())
    }

    #[test]
    fn names_the_running_or_next_free_day() {
        let january = ["SAT 2 JAN 10:00", "TO SUN 10:00"];
        assert_eq!(at("2026-12-30T07:59:59Z"), ["TUE 29 DEC 10:00", "TO WED 10:00"]);
        assert_eq!(at("2026-12-30T08:00:00Z"), january);
        assert_eq!(at("2027-01-02T08:00:00Z"), january);
        assert_eq!(at("2027-01-03T07:59:59Z"), january);
        assert_eq!(at("2027-01-03T08:00:00Z"), ["WED 6 JAN 10:00", "TO THU 10:00"]);
    }

    #[test]
    fn follows_summer_time() {
        assert_eq!(at("2027-07-01T00:00:00Z")[0].split(' ').next_back(), Some("11:00"));
    }

    #[test]
    fn finds_only_slippi_shortcuts() {
        let entry = |n: &str, id: u32, exe: &str| {
            let mut b = [b"\0", n.as_bytes(), b"\0\x02appid\0", &id.to_le_bytes()[..]].concat();
            b.extend([b"\x01Exe\0", exe.as_bytes(), b"\0\0tags\0\x010\0Slippi\0\x08\x08"].concat());
            b
        };
        let mut b = b"\0shortcuts\0".to_vec();
        b.extend(entry("0", 7, "\"/a/Slippi Launcher/netplay/Slippi_Online-x86_64.AppImage\""));
        b.extend(entry("1", 8, "\"/a/Slippi Launcher/other\""));
        b.extend(b"\x08\x08");
        assert_eq!(slippi_ids(&b), Some(vec![7]));
        assert_eq!(slippi_ids(&b[..b.len() - 9]), None);
        assert_eq!(slippi_ids(b"\0shortcuts\0\x08\x08"), Some(vec![]));
    }
}
