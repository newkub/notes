//! Notes use case — wraps the `NotesOps` port.

use std::path::{Path, PathBuf};

use super::ports::NotesOps;

/// One content-search hit inside a note.
#[derive(Debug, Clone)]
pub struct NoteHit {
    /// Note display name.
    pub name: String,
    /// Note file path.
    pub path: PathBuf,
    /// 1-based line number.
    pub line: u32,
    /// Matched line text (trimmed).
    pub text: String,
}

/// Notes operations facade.
pub struct NotesUseCase<A: NotesOps> {
    adapter: A,
}

impl<A: NotesOps> NotesUseCase<A> {
    /// Wrap an adapter.
    pub fn new(adapter: A) -> Self {
        Self { adapter: adapter }
    }

    /// `(name, path, size)` rows.
    pub fn list(&self) -> Vec<(String, PathBuf, u64)> {
        self.adapter.list()
    }

    /// Note content.
    pub fn read(&self, path: &Path) -> String {
        self.adapter.read(path)
    }

    /// Create `<name>.md`.
    pub fn create(&self, name: &str) -> PathBuf {
        self.adapter.create(name)
    }

    /// Delete note.
    pub fn delete(&self, path: &Path) -> std::io::Result<()> {
        self.adapter.delete(path)
    }

    /// `true` when a note named `name` exists.
    pub fn exists(&self, name: &str) -> bool {
        self.adapter.exists(name)
    }

    /// Case-insensitive substring search across note names and bodies.
    /// Returns up to `limit` hits, name-sorted notes, line order preserved.
    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> Vec<NoteHit> {
        let q = query.to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let mut hits = vec![];
        for (name, path, _) in self.list() {
            if name.to_lowercase().contains(&q) {
                hits.push(NoteHit {
                    name: name.clone(),
                    path: path.clone(),
                    line: 0,
                    text: "(title match)".to_string(),
                });
            }
            for (i, line) in self.adapter.read(&path).lines().enumerate() {
                let text = line.trim();
                if text.to_lowercase().contains(&q) {
                    hits.push(NoteHit {
                        name: name.clone(),
                        path: path.clone(),
                        line: i as u32 + 1,
                        text: text.chars().take(200).collect(),
                    });
                    if hits.len() >= limit {
                        return hits;
                    }
                }
            }
        }
        hits
    }

    /// Write `path`'s content to `out` (creating parent dirs).
    pub fn export(&self, path: &Path, out: &Path) -> std::io::Result<()> {
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(out, self.adapter.read(path))
    }
}
