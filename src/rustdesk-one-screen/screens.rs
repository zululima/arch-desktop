// SPDX-License-Identifier: AGPL-3.0-or-later
//! The screens' layout, read and changed through Plasma's kscreen-doctor.

use crate::output_of;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub name: String,
    pub enabled: bool,
    pub priority: i64,
    pub x: i64,
    pub y: i64,
    pub scale: f64,
    pub mode: String,
    pub width: f64,
    pub height: f64,
}

impl Screen {
    fn from_json(o: &Value) -> Option<Self> {
        Some(Self {
            name: o["name"].as_str()?.to_owned(),
            enabled: o["enabled"].as_bool()?,
            priority: o["priority"].as_i64().unwrap_or(0),
            x: o["pos"]["x"].as_i64().unwrap_or(0),
            y: o["pos"]["y"].as_i64().unwrap_or(0),
            scale: o["scale"].as_f64().unwrap_or(1.0),
            mode: o["currentModeId"].as_str().unwrap_or("").to_owned(),
            width: o["size"]["width"].as_f64().unwrap_or(0.0),
            height: o["size"]["height"].as_f64().unwrap_or(0.0),
        })
    }

    fn to_json(&self) -> Value {
        json!({
            "name": self.name, "enabled": self.enabled, "priority": self.priority,
            "pos": {"x": self.x, "y": self.y}, "scale": self.scale, "currentModeId": self.mode,
            "size": {"width": self.width, "height": self.height},
        })
    }

    fn stands_as(&self, saved: &Screen) -> bool {
        self.enabled == saved.enabled
            && (!saved.enabled
                || (self.x, self.y, self.priority) == (saved.x, saved.y, saved.priority)
                    && (self.scale - saved.scale).abs() < 0.01)
    }
}

pub fn read() -> Option<Vec<Screen>> {
    let all: Value = serde_json::from_str(&output_of("kscreen-doctor", &["-j"])?).ok()?;
    let screens: Vec<_> = all["outputs"]
        .as_array()?
        .iter()
        .filter(|o| o["connected"] == true)
        .filter_map(Screen::from_json)
        .collect();
    (!screens.is_empty()).then_some(screens)
}

pub fn main_of(screens: &[Screen]) -> Option<&Screen> {
    screens.iter().filter(|s| s.enabled).min_by_key(|s| s.priority)
}

pub fn load(file: &Path) -> Option<Vec<Screen>> {
    let saved: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    saved.as_array()?.iter().map(Screen::from_json).collect()
}

pub fn save(file: &Path, screens: &[Screen]) -> std::io::Result<()> {
    let text = Value::from_iter(screens.iter().map(Screen::to_json)).to_string();
    let new = file.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(new, file)
}

fn apply(changes: &[String]) {
    let args: Vec<&str> = changes.iter().map(String::as_str).collect();
    output_of("kscreen-doctor", &args);
}

/// Turns every screen but the main one off and gives that one the scale. True once it is so.
pub fn leave_one(now: &[Screen], scale: f64) -> bool {
    let Some(main) = main_of(now) else { return false };
    let mut changes = vec![
        format!("output.{}.position.0,0", main.name),
        format!("output.{}.scale.{scale}", main.name),
    ];
    let others = now.iter().filter(|s| s.enabled && s.name != main.name);
    changes.extend(others.map(|s| format!("output.{}.disable", s.name)));
    apply(&changes);
    read().is_some_and(|after| stands_alone(&after, scale))
}

pub fn stands_alone(screens: &[Screen], scale: f64) -> bool {
    let mut on = screens.iter().filter(|s| s.enabled);
    on.next().is_some_and(|s| (s.scale - scale).abs() < 0.01) && on.next().is_none()
}

/// Puts a saved layout back, apart from screens that are no longer plugged in. True once it is so.
pub fn put_back(saved: &[Screen]) -> bool {
    let Some(now) = read() else { return false };
    let main = main_of(saved).map(|s| s.name.as_str());
    let mut changes = Vec::new();
    for s in saved.iter().filter(|s| s.enabled && now.iter().any(|n| n.name == s.name)) {
        let mut set = |what: String| changes.push(format!("output.{}.{what}", s.name));
        set("enable".into());
        // The main screen stayed on, and a game may have changed its mode for as long as it runs.
        if Some(s.name.as_str()) != main {
            set(format!("mode.{}", s.mode));
        }
        set(format!("position.{},{}", s.x, s.y));
        set(format!("scale.{}", s.scale));
        set(format!("priority.{}", s.priority));
    }
    apply(&changes);
    let Some(after) = read() else { return false };
    after.iter().all(|a| saved.iter().find(|s| s.name == a.name).is_none_or(|s| a.stands_as(s)))
}
