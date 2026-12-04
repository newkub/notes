//! Port traits — the boundary between application logic and adapters.

use std::path::{Path, PathBuf};

/// Notes backend port — markdown note files in a directory.
pub trait NotesOps {
    /// `(name, path, size)` rows sorted by name.
    fn list(&self) -> Vec<(String, PathBuf, u64)>;
    /// Note content (lossy, capped).
    fn read(&self, path: &Path) -> String;
    /// Create `<name>.md`; returns path.
    fn create(&self, name: &str) -> PathBuf;
    /// Delete note file.
    fn delete(&self, path: &Path) -> std::io::Result<()>;
    /// Whether a `.md` file exists for `name`.
    fn exists(&self, name: &str) -> bool;
}

/// Settings backend port — key/value config under the data dir.
pub trait SettingsOps {
    /// Current value for `key` (falls back to `default`).
    fn get(&self, key: &str, default: &str) -> String;
    /// Persist `value` for `key`.
    fn set(&mut self, key: &str, value: &str);
}
