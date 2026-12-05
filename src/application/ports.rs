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
    /// Append `text` to `path` (creates the file if missing).
    fn append(&self, path: &Path, text: &str) -> std::io::Result<()>;
    /// Raw bytes of `path` (no size cap, no UTF-8 lossiness).
    fn read_bytes(&self, path: &Path) -> std::io::Result<Vec<u8>>;
    /// Write raw bytes to `path` (creating parent dirs).
    fn write_bytes(&self, path: &Path, data: &[u8]) -> std::io::Result<()>;
}

/// Settings backend port — key/value config under the data dir.
pub trait SettingsOps {
    /// Current value for `key` (falls back to `default`).
    fn get(&self, key: &str, default: &str) -> String;
    /// Persist `value` for `key`.
    fn set(&mut self, key: &str, value: &str);
}
