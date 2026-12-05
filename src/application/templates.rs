//! Note templates — shared by `new --tpl` (CLI) and the TUI `n` key.
//!
//! Resolution order for template `name`:
//! 1. `<data-dir>/templates/<name>.md` — file template (verbatim content).
//! 2. `<data-dir>/templates.toml` — `[templates]` table, `name = "content"`.

use std::path::Path;

/// Template body for `name`, or `None` when no template matches.
#[must_use]
pub fn content_for(data_dir: &Path, name: &str) -> Option<String> {
    file_template(data_dir, name).or_else(|| toml_template(data_dir, name))
}

/// `<data-dir>/templates/<name>.md`.
fn file_template(data_dir: &Path, name: &str) -> Option<String> {
    let safe = crate::application::validate::name(name).ok()?;
    let path = data_dir.join("templates").join(format!("{safe}.md"));
    std::fs::read_to_string(path).ok().filter(|s| !s.is_empty())
}

/// `[templates]` entry in `<data-dir>/templates.toml`.
fn toml_template(data_dir: &Path, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(data_dir.join("templates.toml")).ok()?;
    let mut in_t = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_t = t == "[templates]";
            continue;
        }
        if in_t {
            if let Some((k, v)) = t.split_once('=') {
                if k.trim() == name {
                    let content = v.trim().trim_matches('"');
                    if !content.is_empty() {
                        return Some(content.to_string());
                    }
                }
            }
        }
    }
    None
}
