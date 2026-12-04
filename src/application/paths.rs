//! Data-dir resolution — single source for where cli-notes stores state.
//!
//! Priority: explicit `--data-dir` > `CLI_NOTES_HOME` env > `~/cli-notes`.
//! Notes live in `<data-dir>/notes/*.md`, settings in
//! `<data-dir>/settings.json`, exports in `<data-dir>/exports/`.

use std::path::{Path, PathBuf};

/// Resolve the data dir. `flag` is the `--data-dir` CLI value (if any).
#[must_use]
pub fn data_dir(flag: Option<&Path>) -> PathBuf {
    if let Some(d) = flag {
        if !d.as_os_str().is_empty() {
            return d.to_path_buf();
        }
    }
    if let Ok(d) = std::env::var("CLI_NOTES_HOME") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    home_dir().join("cli-notes")
}

/// `$HOME` on unix, `%USERPROFILE%` on Windows, `.` as last resort.
#[must_use]
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `<data>/notes` — markdown note directory.
#[must_use]
pub fn notes_dir(data: &Path) -> PathBuf {
    data.join("notes")
}

/// `<data>/settings.json`.
#[must_use]
pub fn settings_path(data: &Path) -> PathBuf {
    data.join("settings.json")
}

/// `<data>/exports` — CLI `export` output directory.
#[must_use]
pub fn exports_dir(data: &Path) -> PathBuf {
    data.join("exports")
}
