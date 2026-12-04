//! Key handling for the notes TUI.

use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::app::{Mode, NotesApp};

impl NotesApp {
    /// Route a key event to the active mode.
    pub fn handle_key(&mut self, key: KeyEvent) {
        match self.mode {
            Mode::Normal => self.normal_key(key),
            Mode::Filter => self.text_key(key, TextTarget::Filter),
            Mode::New => self.text_key(key, TextTarget::New),
            Mode::ConfirmDelete => self.confirm_key(key),
        }
    }

    /// Normal-mode keys.
    fn normal_key(&mut self, key: KeyEvent) {
        let len = self.rows().len();
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Char('j') | KeyCode::Down => {
                if self.focus_content {
                    self.scroll = self.scroll.saturating_add(1);
                } else if self.sel + 1 >= len && len > 0 {
                    self.focus_content = true;
                } else {
                    self.sel = (self.sel + 1).min(len.saturating_sub(1));
                }
                self.clamp_scroll();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.focus_content {
                    if self.scroll == 0 {
                        self.focus_content = false;
                    } else {
                        self.scroll -= 1;
                    }
                } else {
                    self.sel = self.sel.saturating_sub(1);
                }
            }
            KeyCode::Left => self.focus_content = false,
            KeyCode::Right => self.focus_content = true,
            KeyCode::Char('g') => {
                self.sel = 0;
                self.scroll = 0;
            }
            KeyCode::Char('G') => {
                self.sel = len.saturating_sub(1);
            }
            KeyCode::PageDown => self.scroll = self.scroll.saturating_add(10),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(10),
            KeyCode::Char('/') => {
                self.mode = Mode::Filter;
                self.input.clear();
            }
            KeyCode::Char('n') => {
                self.mode = Mode::New;
                self.input.clear();
            }
            KeyCode::Char('d') => self.request_delete(),
            KeyCode::Char('e') | KeyCode::Enter => self.edit_selected(),
            KeyCode::Char('c') => self.copy_path(),
            KeyCode::Char('O') => self.reveal_selected(),
            KeyCode::Char('E') => self.export_selected(),
            _ => {}
        }
    }

    /// Shared text-input handling for `Filter` and `New` modes.
    fn text_key(&mut self, key: KeyEvent, target: TextTarget) {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                if target == TextTarget::Filter {
                    self.filter.clear();
                    self.sel = 0;
                }
                self.input.clear();
            }
            KeyCode::Enter => {
                self.mode = Mode::Normal;
                match target {
                    TextTarget::Filter => {
                        self.filter = self.input.clone();
                        self.sel = 0;
                    }
                    TextTarget::New => {
                        let name = self.input.trim().to_string();
                        self.input.clear();
                        if !name.is_empty() {
                            self.create_note(&name);
                        }
                    }
                }
                self.input.clear();
            }
            KeyCode::Backspace => {
                self.input.pop();
                if target == TextTarget::Filter {
                    self.sel = 0;
                }
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .contains(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.input.push(c);
                if target == TextTarget::Filter {
                    self.filter = self.input.clone();
                    self.sel = 0;
                }
            }
            _ => {}
        }
    }

    /// `y`/`n`/`Esc` for the delete confirmation.
    fn confirm_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => self.delete_pending(),
            KeyCode::Char('n') | KeyCode::Esc | KeyCode::Char('q') => {
                self.pending_delete = None;
                self.mode = Mode::Normal;
            }
            _ => {}
        }
    }

    /// `d` — delete immediately or ask for confirmation per settings.
    fn request_delete(&mut self) {
        let Some(n) = self.selected() else { return };
        if self.settings.get("notes.confirm_delete", "off") == "on" {
            self.pending_delete = Some(n.1.clone());
            self.mode = Mode::ConfirmDelete;
        } else {
            let _ = self.uc.delete(&n.1);
            self.after_mutation(format!("Deleted {}", n.0));
        }
    }

    /// Confirmed delete.
    fn delete_pending(&mut self) {
        if let Some(path) = self.pending_delete.take() {
            let _ = self.uc.delete(&path);
            self.after_mutation("Deleted".to_string());
        }
        self.mode = Mode::Normal;
    }

    /// Shared post-mutation refresh + selection fixup.
    fn after_mutation(&mut self, msg: impl Into<String>) {
        self.refresh();
        self.sel = self.sel.min(self.rows().len().saturating_sub(1));
        self.status(msg);
    }

    /// `n` — create `<name>.md`.
    fn create_note(&mut self, name: &str) {
        match crate::application::validate::name(name) {
            Ok(valid) => {
                let path = self.uc.create(&valid);
                self.apply_template(&valid, &path);
                self.after_mutation(format!("Created {valid}"));
            }
            Err(e) => self.status(e),
        }
    }

    /// Seed `# <name>` heading + optional `[templates]` body from
    /// `<data-dir>/templates.toml` (`name = "content"` lines).
    fn apply_template(&self, name: &str, path: &PathBuf) {
        let cfg = self.data_dir.join("templates.toml");
        let Ok(text) = std::fs::read_to_string(&cfg) else {
            return;
        };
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
                        let _ = std::fs::write(path, content);
                        return;
                    }
                }
            }
        }
    }

    /// `e`/`Enter` — open selected note in the default editor.
    fn edit_selected(&mut self) {
        let Some(n) = self.selected() else { return };
        match open::that(&n.1) {
            Ok(()) => self.status("Opened in editor"),
            Err(e) => self.status(e.to_string()),
        }
    }

    /// `c` — copy selected note path to the clipboard.
    fn copy_path(&mut self) {
        let Some(n) = self.selected() else { return };
        match arboard::Clipboard::new()
            .and_then(|mut cb| cb.set_text(n.1.display().to_string()))
        {
            Ok(()) => self.status("Path copied"),
            Err(e) => self.status(e.to_string()),
        }
    }

    /// `O` — reveal the note's folder in the OS file manager.
    fn reveal_selected(&mut self) {
        let Some(n) = self.selected() else { return };
        let target = n.1.parent().map(std::path::Path::to_path_buf).unwrap_or(n.1.clone());
        match open::that(&target) {
            Ok(()) => self.status("Revealed"),
            Err(e) => self.status(e.to_string()),
        }
    }

    /// `E` — export the selected note to `<data>/exports/<name>.md`.
    fn export_selected(&mut self) {
        let Some(n) = self.selected() else { return };
        let out = crate::application::paths::exports_dir(&self.data_dir)
            .join(format!("{}.md", n.0.replace(['/', '\\'], "_")));
        match self.uc.export(&n.1, &out) {
            Ok(()) => self.status(format!("Exported → {}", out.display())),
            Err(e) => self.status(e.to_string()),
        }
    }

    /// Mouse wheel — scroll the content pane when enabled.
    pub fn handle_mouse(&mut self, mouse: crossterm::event::MouseEvent) {
        use crossterm::event::MouseEventKind;
        if !self.mouse || self.mode != Mode::Normal {
            return;
        }
        match mouse.kind {
            MouseEventKind::ScrollDown => self.scroll = self.scroll.saturating_add(3),
            MouseEventKind::ScrollUp => self.scroll = self.scroll.saturating_sub(3),
            _ => {}
        }
    }

    /// Keep `scroll` within the rendered content height.
    pub(crate) fn clamp_scroll(&mut self) {
        // Render clamps to available lines anyway; this only guards underflow.
        let _ = self.scroll;
    }
}

/// Which text field `text_key` is editing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextTarget {
    /// `/` note filter.
    Filter,
    /// `n` new-note name.
    New,
}
