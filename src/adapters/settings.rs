//! Settings store — `<data-dir>/settings.json` (flat key→string object).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::application::ports::SettingsOps;

/// Settings key→value store.
#[derive(Debug, Default)]
pub struct Settings {
    map: BTreeMap<String, String>,
    path: PathBuf,
}

/// Known setting keys with allowed values (`ui.mouse` is read by the TUI).
pub const OPTIONS: &[(&str, &str, &[&str])] = &[
    ("ui.mouse", "Mouse wheel scroll", &["off", "on"]),
    (
        "notes.confirm_delete",
        "Confirm before delete (TUI)",
        &["off", "on"],
    ),
];

impl Settings {
    /// Load `<data-dir>/settings.json` (missing file = empty defaults).
    #[must_use]
    pub fn load(data_dir: &Path) -> Self {
        let path = crate::application::paths::settings_path(data_dir);
        Self {
            map: read_json(&path),
            path,
        }
    }

    /// Get a value (default `d`).
    #[must_use]
    pub fn get(&self, key: &str, default: &str) -> String {
        self.map.get(key).cloned().unwrap_or_else(|| default.into())
    }

    /// Set + persist.
    pub fn set(&mut self, key: &str, value: &str) {
        let Ok(key) = crate::application::validate::setting_key(key) else {
            return;
        };
        self.map.insert(key, value.into());
        save_json(&self.path, &self.map);
    }
}

impl SettingsOps for Settings {
    fn get(&self, key: &str, default: &str) -> String {
        Settings::get(self, key, default)
    }
    fn set(&mut self, key: &str, value: &str) {
        Settings::set(self, key, value);
    }
}

/// Read `settings.json` (object of string values).
fn read_json(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(&text) {
            for (k, val) in o {
                if let Some(s) = val.as_str() {
                    map.insert(k, s.to_string());
                }
            }
        }
    }
    map
}

fn save_json(path: &Path, map: &BTreeMap<String, String>) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut o = Map::new();
    for (k, v) in map {
        o.insert(k.clone(), Value::String(v.clone()));
    }
    let _ = std::fs::write(path, Value::Object(o).to_string());
}
