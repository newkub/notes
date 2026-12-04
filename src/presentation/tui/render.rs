//! Frame rendering for the notes TUI.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::{MarkdownBlock, Panel};

use super::app::{Mode, NotesApp};
use super::theme::selection_bg;

impl NotesApp {
    /// Draw the whole frame.
    pub fn render(&mut self, frame: &mut Frame<'_>) {
        let area = frame.area();
        frame.render_widget(
            Paragraph::new("").style(Style::new().bg(self.theme.bg)),
            area,
        );

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0), Constraint::Length(1)])
            .split(area);

        self.render_header(rows[0], frame);
        self.render_body(rows[1], frame);
        self.render_footer(rows[2], frame);

        if self.mode == Mode::ConfirmDelete {
            self.render_confirm(frame);
        }
    }

    /// `cli-notes — <data-dir>` title line.
    fn render_header(&self, area: Rect, frame: &mut Frame<'_>) {
        let title = format!(" cli-notes · {} ", self.data_dir.display());
        let line = Line::from(vec![
            Span::styled(title, self.theme.primary_style()),
            Span::styled(
                format!(" {} note{} ", self.notes.len(), if self.notes.len() == 1 { "" } else { "s" }),
                self.theme.muted_style(),
            ),
        ]);
        Paragraph::new(line).render(area, frame.buffer_mut());
    }

    /// Notes list | markdown content.
    fn render_body(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(28), Constraint::Min(0)])
            .split(area);

        // --- left: note list ---
        let title = if self.filter.is_empty() {
            " Notes ".to_string()
        } else {
            format!(" Notes /{} ", self.filter)
        };
        let block = Panel::new(&self.theme).title(title).into_block();
        let inner = block.inner(cols[0]);
        block.render(cols[0], frame.buffer_mut());
        let rows = self.rows();
        let lines: Vec<Line<'static>> = rows
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let sel = i == self.sel && !self.focus_content;
                let style = if sel {
                    Style::new().bg(selection_bg()).add_modifier(Modifier::BOLD)
                } else {
                    self.theme.fg_style()
                };
                Line::from(vec![
                    Span::styled(if sel { "● " } else { "  " }, self.theme.primary_style()),
                    Span::styled(format!("{} ", n.0), style),
                    Span::styled(
                        crate::domain::format_size(n.2),
                        self.theme.muted_style(),
                    ),
                ])
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());

        // --- right: markdown content ---
        self.content_area = Some(cols[1]);
        let block = Panel::new(&self.theme)
            .title(format!(
                " {} · j/k move · / filter · n new · d del · e edit · E export · q quit ",
                rows.get(self.sel)
                    .map(|n| n.0.as_str())
                    .unwrap_or("—")
            ))
            .into_block();
        let inner = block.inner(cols[1]);
        block.render(cols[1], frame.buffer_mut());
        if let Some(n) = rows.get(self.sel) {
            let content = self.uc.read(&n.1);
            let text = MarkdownBlock::new(&self.theme).content(&content).into_text();
            Paragraph::new(text)
                .scroll((self.scroll, 0))
                .render(inner, frame.buffer_mut());
        } else {
            Paragraph::new("(no notes — press n to create)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
        }
    }

    /// Status/footer line — mode prompt or last message.
    fn render_footer(&self, area: Rect, frame: &mut Frame<'_>) {
        let line = match self.mode {
            Mode::Filter => Line::from(vec![
                Span::styled(" filter: ", self.theme.primary_style()),
                Span::raw(self.input.clone()),
                Span::styled("  (Enter ok · Esc clear)", self.theme.muted_style()),
            ]),
            Mode::New => Line::from(vec![
                Span::styled(" new note: ", self.theme.primary_style()),
                Span::raw(self.input.clone()),
                Span::styled("  (Enter create · Esc cancel)", self.theme.muted_style()),
            ]),
            Mode::ConfirmDelete => Line::from(Span::styled(
                " delete selected note? y/n",
                self.theme.warning_style(),
            )),
            Mode::Normal => Line::from(Span::styled(
                if self.message.is_empty() {
                    format!(" {} ", self.data_dir.join("notes").display())
                } else {
                    format!(" {} ", self.message)
                },
                self.theme.muted_style(),
            )),
        };
        Paragraph::new(line).render(area, frame.buffer_mut());
    }

    /// Centered delete-confirmation popup.
    fn render_confirm(&self, frame: &mut Frame<'_>) {
        let Some(n) = self.selected() else { return };
        let text = format!("Delete note \"{}\"?", n.0);
        let w = (text.chars().count() as u16 + 8).min(frame.area().width.saturating_sub(4));
        let h = 5u16;
        let area = Rect {
            x: frame.area().width.saturating_sub(w) / 2,
            y: frame.area().height.saturating_sub(h) / 2,
            width: w,
            height: h,
        };
        let block = Panel::new(&self.theme)
            .title(" confirm ")
            .highlight(true, &self.theme)
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        Paragraph::new(text).render(inner, frame.buffer_mut());
    }
}
