//! Notes use case — wraps the `NotesOps` port.

use std::path::{Path, PathBuf};

use super::ports::NotesOps;
use crate::domain::{frontmatter, is_locked_content};

/// What produced a [`NoteHit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    /// Note name/filename contains the query.
    Name,
    /// A frontmatter tag contains the query.
    Tag,
    /// A markdown heading line contains the query.
    Heading,
    /// Any other body line contains the query.
    Body,
}

impl HitKind {
    /// Stable string for `--json` output.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Tag => "tag",
            Self::Heading => "heading",
            Self::Body => "body",
        }
    }

    /// Relevance score — higher sorts first (name > tag > heading > body).
    #[must_use]
    pub fn score(self) -> u32 {
        match self {
            Self::Name => 100,
            Self::Tag => 90,
            Self::Heading => 60,
            Self::Body => 40,
        }
    }
}

/// One content-search hit inside a note.
#[derive(Debug, Clone)]
pub struct NoteHit {
    /// Note display name.
    pub name: String,
    /// Note file path.
    pub path: PathBuf,
    /// 1-based line number (`0` for name/tag-level hits).
    pub line: u32,
    /// Matched line text (trimmed) or a short descriptor.
    pub text: String,
    /// What matched — drives `score` and the `--json` `match` field.
    pub kind: HitKind,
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

    /// Resolve `<name>` (case-insensitive, `.md` suffix optional) to a row.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<(String, PathBuf, u64)> {
        let want = name.trim().to_lowercase();
        let want = want.strip_suffix(".md").unwrap_or(&want).to_string();
        self.list()
            .into_iter()
            .find(|(n, _, _)| n.to_lowercase() == want)
    }

    /// Note content.
    pub fn read(&self, path: &Path) -> String {
        self.adapter.read(path)
    }

    /// Raw note bytes (unlocked content only is meaningful).
    pub fn read_bytes(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.adapter.read_bytes(path)
    }

    /// Write raw bytes to `path`.
    pub fn write_bytes(&self, path: &Path, data: &[u8]) -> std::io::Result<()> {
        self.adapter.write_bytes(path, data)
    }

    /// Write UTF-8 `content` to `path`.
    pub fn write(&self, path: &Path, content: &str) -> std::io::Result<()> {
        self.write_bytes(path, content.as_bytes())
    }

    /// Create `<name>.md` (seeds `# <name>` heading).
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

    /// `true` when `path` holds encrypted (locked) content.
    #[must_use]
    pub fn is_locked(&self, path: &Path) -> bool {
        self.read_bytes(path)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .is_some_and(|c| is_locked_content(&c))
    }

    /// Frontmatter tags of the note at `path`.
    #[must_use]
    pub fn tags_of(&self, path: &Path) -> Vec<String> {
        frontmatter::tags(&self.read(path))
    }

    /// Rewrite `path`'s frontmatter tags.
    pub fn set_tags(&self, path: &Path, tags: &[String]) -> std::io::Result<()> {
        self.write(path, &frontmatter::with_tags(&self.read(path), tags))
    }

    /// Append `text` to the note at `path`, keeping line separation tidy:
    /// a newline is inserted when the file does not already end with one,
    /// and a trailing newline is ensured.
    pub fn append(&self, path: &Path, text: &str) -> std::io::Result<()> {
        let existing = self.read(path);
        let mut out = String::with_capacity(existing.len() + text.len() + 2);
        out.push_str(&existing);
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(text.trim_end_matches('\n'));
        out.push('\n');
        self.write(path, &out)
    }

    /// Case-insensitive substring search across names, tags, headings and
    /// bodies. Hits are ranked name > tag > heading > body, then name/line
    /// order; truncated to `limit`.
    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> Vec<NoteHit> {
        let q = query.to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let mut hits = vec![];
        for (name, path, _) in self.list() {
            let content = self.read(&path);
            let locked = is_locked_content(&content);

            if name.to_lowercase().contains(&q) {
                hits.push(NoteHit {
                    name: name.clone(),
                    path: path.clone(),
                    line: 0,
                    text: "(name match)".to_string(),
                    kind: HitKind::Name,
                });
            }
            if locked {
                continue; // encrypted body/tags are not searchable
            }
            for tag in frontmatter::tags(&content) {
                if tag.to_lowercase().contains(&q) {
                    hits.push(NoteHit {
                        name: name.clone(),
                        path: path.clone(),
                        line: 0,
                        text: format!("tag: {tag}"),
                        kind: HitKind::Tag,
                    });
                }
            }
            let in_frontmatter = frontmatter::has_frontmatter(&content);
            let mut offset = 0usize;
            if in_frontmatter {
                // Skip the `---` fenced block for line matching.
                let lines: Vec<&str> = content.lines().collect();
                let mut end = lines.len();
                for (i, l) in lines.iter().enumerate().skip(1) {
                    if l.trim() == "---" {
                        end = i + 1;
                        break;
                    }
                }
                offset = end;
            }
            for (i, line) in content.lines().enumerate().skip(offset) {
                let text = line.trim();
                if text.is_empty() || !text.to_lowercase().contains(&q) {
                    continue;
                }
                let heading = text.starts_with('#');
                hits.push(NoteHit {
                    name: name.clone(),
                    path: path.clone(),
                    line: i as u32 + 1,
                    text: text.chars().take(200).collect(),
                    kind: if heading { HitKind::Heading } else { HitKind::Body },
                });
            }
        }
        hits.sort_by(|a, b| {
            b.kind
                .score()
                .cmp(&a.kind.score())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.line.cmp(&b.line))
        });
        hits.truncate(limit);
        hits
    }

    /// Write `path`'s content to `out` (creating parent dirs).
    pub fn export(&self, path: &Path, out: &Path) -> std::io::Result<()> {
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir)?;
        }
        self.write(out, &self.read(path))
    }
}
