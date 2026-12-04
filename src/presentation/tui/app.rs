//! The notes app — owns UI state; keys/render/run live in sibling files.

use std::path::PathBuf;

use ratatui_ui::Theme;

use crate::adapters::notes::NoteStore;
use crate::adapters::settings::Settings;
use crate::application::notes::NotesUseCase;
use crate::application::settings::SettingsUseCase;
use crate::shared::kernel::Result;

use super::theme::github_dark_dimmed;

/// Modal/input mode the app is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Normal navigation.
    Normal,
    /// `/` incremental filter — `input` holds the query.
    Filter,
    /// `n` new note — `input` holds the name.
    New,
    /// `d` delete confirmation (`pending_delete` holds the path).
    ConfirmDelete,
}

/// A `(name, path, size)` note row.
pub type NoteRow = (String, PathBuf, u64);

/// The cli-notes application.
pub struct NotesApp {
    /// Notes use case over the `NotesOps` port.
    pub uc: NotesUseCase<NoteStore>,
    /// Settings use case (`ui.mouse`, `notes.confirm_delete`).
    pub settings: SettingsUseCase<Settings>,
    /// Resolved data dir (notes live under `<data>/notes`).
    pub data_dir: PathBuf,
    /// Active theme.
    pub theme: Theme,
    /// Cached note rows.
    pub notes: Vec<NoteRow>,
    /// Selected row index.
    pub sel: usize,
    /// `/` filter text.
    pub filter: String,
    /// Content pane scroll offset (lines).
    pub scroll: u16,
    /// Current modal mode.
    pub mode: Mode,
    /// Text input for `Filter`/`New` modes.
    pub input: String,
    /// Note pending deletion in `ConfirmDelete` mode.
    pub pending_delete: Option<PathBuf>,
    /// One-line status message (replaces toasts).
    pub message: String,
    /// Set by `q`/`Esc` at top level.
    pub should_quit: bool,
    /// Whether the content pane is focused (right side).
    pub focus_content: bool,
    /// Mouse wheel scroll enabled (`ui.mouse` setting).
    pub mouse: bool,
    /// Content pane rect from last render (mouse hit-test).
    pub content_area: Option<ratatui::layout::Rect>,
}

impl NotesApp {
    /// Build the app for `data_dir` (created on demand by the adapter).
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        let store = NoteStore::load(&data_dir);
        let settings = SettingsUseCase::new(Settings::load(&data_dir));
        let mouse = settings.get("ui.mouse", "on") == "on";
        let mut app = Self {
            uc: NotesUseCase::new(store),
            settings,
            data_dir,
            theme: github_dark_dimmed(),
            notes: vec![],
            sel: 0,
            filter: String::new(),
            scroll: 0,
            mode: Mode::Normal,
            input: String::new(),
            pending_delete: None,
            message: String::new(),
            should_quit: false,
            focus_content: false,
            mouse,
            content_area: None,
        };
        app.refresh();
        Ok(app)
    }

    /// Reload note rows from the store.
    pub fn refresh(&mut self) {
        self.notes = self.uc.list();
        if self.sel >= self.notes.len() {
            self.sel = self.notes.len().saturating_sub(1);
        }
    }

    /// Notes matching the `/` filter (name or content substring).
    #[must_use]
    pub fn rows(&self) -> Vec<NoteRow> {
        let f = self.filter.to_lowercase();
        if f.is_empty() {
            return self.notes.clone();
        }
        self.notes
            .iter()
            .filter(|n| {
                n.0.to_lowercase().contains(&f)
                    || std::fs::read_to_string(&n.1)
                        .map(|c| c.to_lowercase().contains(&f))
                        .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    /// Selected note row (filtered view).
    #[must_use]
    pub fn selected(&self) -> Option<NoteRow> {
        self.rows().get(self.sel).cloned()
    }

    /// Set the status line message.
    pub fn status(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
    }
}
