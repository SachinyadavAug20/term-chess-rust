//! Tab 1: Game Archive & PGN Replay Browser.

use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Padding, Widget};
use std::path::PathBuf;

/// A saved game entry.
#[derive(Debug, Clone)]
pub struct GameEntry {
    pub date: String,
    pub opponent: String,
    pub result: String,
    pub moves: usize,
    pub opening: String,
    pub pgn_path: PathBuf,
}

/// Archive model: list of saved games with selection.
#[derive(Debug, Clone, Default)]
pub struct ArchiveModel {
    pub games: Vec<GameEntry>,
    pub selected: usize,
    pub scroll: usize,
}

impl ArchiveModel {
    pub fn selected_game(&self) -> Option<&GameEntry> {
        if self.games.is_empty() {
            return None;
        }
        let idx = self.selected.min(self.games.len() - 1);
        self.games.get(idx)
    }

    pub fn next(&mut self) {
        if self.games.is_empty() {
            return;
        }
        self.selected = (self.selected + 1).min(self.games.len() - 1);
        if self.selected >= self.scroll + 10 {
            self.scroll = self.selected - 9;
        }
    }

    pub fn prev(&mut self) {
        if self.games.is_empty() {
            return;
        }
        self.selected = self.selected.saturating_sub(1);
        if self.selected < self.scroll {
            self.scroll = self.selected;
        }
    }

    pub fn visible_range(&self) -> (usize, usize) {
        if self.games.is_empty() {
            return (0, 0);
        }
        let end = (self.scroll + 10).min(self.games.len());
        (self.scroll, end)
    }
}

/// Render the archive tab.
pub fn render_archive(
    buf: &mut Buffer,
    area: Rect,
    model: &ArchiveModel,
    theme: &UiPalette,
    _tick: u64,
) {
    let inner = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " game archive ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
        .padding(Padding::horizontal(1))
        .inner(area);
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " game archive ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
        .padding(Padding::horizontal(1))
        .render(area, buf);

    let (start, end) = model.visible_range();
    let mut yy = inner.top();
    let emit = |buf: &mut Buffer, yy: &mut u16, inner: Rect, line: Line| {
        if *yy >= inner.bottom() {
            return;
        }
        let rect = Rect {
            x: inner.left(),
            y: *yy,
            width: inner.width,
            height: 1,
        };
        line.render(rect, buf);
        *yy += 1;
    };

    // Column header.
    emit(
        buf,
        &mut yy,
        inner,
        Line::from(vec![
            Span::styled("  Date        ", theme.style(Role::Highlight)),
            Span::styled("Opponent       ", theme.style(Role::Highlight)),
            Span::styled("Result  ", theme.style(Role::Highlight)),
            Span::styled("Moves  ", theme.style(Role::Highlight)),
            Span::styled("Opening", theme.style(Role::Highlight)),
        ]),
    );
    emit(buf, &mut yy, inner, Line::from(""));

    if model.games.is_empty() {
        emit(
            buf,
            &mut yy,
            inner,
            Line::from(Span::styled(
                "  No saved games yet. Completed games auto-save as PGN.",
                theme.style(Role::Muted),
            )),
        );
    } else {
        for i in start..end {
            let g = &model.games[i];
            let selected = i == model.selected;
            let base = if selected {
                theme
                    .style(Role::Accent)
                    .add_modifier(ratatui::style::Modifier::BOLD)
            } else {
                theme.style(Role::Fg)
            };
            let prefix = if selected { "▸ " } else { "  " };
            let result_color = match g.result.as_str() {
                "1-0" => theme.style(Role::Success),
                "0-1" => theme.style(Role::Error),
                _ => theme.style(Role::Warn),
            };
            emit(
                buf,
                &mut yy,
                inner,
                Line::from(vec![
                    Span::styled(prefix, base),
                    Span::styled(format!("{:<12}", g.date), base),
                    Span::styled(format!("{:<14}", g.opponent), base),
                    Span::styled(format!("{:<7}", g.result), result_color),
                    Span::styled(format!("{:<6}", g.moves), base),
                    Span::styled(&g.opening, base),
                ]),
            );
        }
    }

    emit(buf, &mut yy, inner, Line::from(""));
    emit(
        buf,
        &mut yy,
        inner,
        Line::from(vec![Span::styled(
            "  [Enter] Replay on Board   [c] Copy PGN   [d] Delete   ",
            theme.style(Role::Muted),
        )]),
    );
}
