//! Notes store — markdown notes under `<data-dir>/notes/*.md`.

use std::path::{Path, PathBuf};

use crate::application::ports::NotesOps;
use crate::application::validate;

/// One note file.
#[derive(Debug, Clone)]
pub struct Note {
    /// Display name (file stem).
    pub name: String,
    /// Full path.
    pub path: PathBuf,
    /// Size in bytes.
    pub size: u64,
}

/// Notes directory manager.
#[derive(Debug)]
pub struct NoteStore {
    dir: PathBuf,
}

impl NoteStore {
    /// Open `<data-dir>/notes`, creating it.
    #[must_use]
    pub fn load(data_dir: &Path) -> Self {
        let dir = crate::application::paths::notes_dir(data_dir);
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    /// Directory this store manages.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// List `.md` notes sorted by name.
    #[must_use]
    pub fn list(&self) -> Vec<Note> {
        let mut out = vec![];
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.filter_map(std::result::Result::ok) {
                let p = e.path();
                let is_md = p.extension().is_some_and(|x| x == "md");
                if p.is_file() && is_md {
                    out.push(Note {
                        name: p
                            .file_stem()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        size: e.metadata().map(|m| m.len()).unwrap_or(0),
                        path: p,
                    });
                }
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    /// Read note content (lossy UTF-8, capped 256KB).
    #[must_use]
    pub fn read(&self, note: &Note) -> String {
        std::fs::read(&note.path)
            .map(|b| {
                let cap = b.len().min(256 * 1024);
                String::from_utf8_lossy(&b[..cap]).into_owned()
            })
            .unwrap_or_default()
    }

    /// Create a note; returns its path. Seeds `# <name>` heading.
    pub fn create(&self, name: &str) -> PathBuf {
        let safe = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let path = self.dir.join(format!("{safe}.md"));
        if !path.exists() {
            let _ = std::fs::write(&path, format!("# {safe}\n\n"));
        }
        path
    }

    /// Resolve a note by display name or file stem → path (case-insensitive).
    #[must_use]
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let want = name.trim().to_lowercase();
        let want = want.strip_suffix(".md").unwrap_or(&want).to_string();
        self.list()
            .into_iter()
            .find(|n| n.name.to_lowercase() == want)
            .map(|n| n.path)
    }

    /// Delete a note file.
    pub fn delete(&self, note: &Note) -> std::io::Result<()> {
        std::fs::remove_file(&note.path)
    }
}

impl NotesOps for NoteStore {
    fn list(&self) -> Vec<(String, PathBuf, u64)> {
        self.list()
            .into_iter()
            .map(|n| (n.name, n.path, n.size))
            .collect()
    }
    fn read(&self, path: &Path) -> String {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.read(&Note {
            name,
            path: path.to_path_buf(),
            size: 0,
        })
    }
    fn create(&self, name: &str) -> PathBuf {
        NoteStore::create(self, name)
    }
    fn delete(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }
    fn exists(&self, name: &str) -> bool {
        self.find(name).is_some()
    }
    fn append(&self, path: &Path, text: &str) -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        f.write_all(text.as_bytes())
    }
    fn read_bytes(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }
    fn write_bytes(&self, path: &Path, data: &[u8]) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, data)
    }
}

/// Create a validated note name for `create` (used by the CLI).
pub fn validated_name(raw: &str) -> Result<String, String> {
    validate::name(raw)
}
