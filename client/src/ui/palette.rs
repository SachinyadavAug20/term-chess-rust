//! Command Palette: Ctrl+K / : from Lobby or Match.

use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Widget};

/// Command palette state.
#[derive(Debug, Clone, Default)]
pub struct PaletteModel {
    pub open: bool,
    pub input: String,
    pub cursor: usize,
    pub error: Option<String>,
    pub filtered: Vec<(usize, &'static str)>, // (original index, command)
}

/// Available commands.
const COMMANDS: &[(&str, &str)] = &[
    (
        "skin",
        "Switch board skin (tournament / walnut / midnight / high-contrast)",
    ),
    (
        "pieces",
        "Switch piece style (hd / pixel / unicode / ascii)",
    ),
    ("flip", "Flip board orientation"),
    ("zen", "Toggle zen mode (hide sidebar)"),
    ("vfx", "Toggle visual effects"),
    ("manual", "Open the manual pager"),
    ("browser", "Open the browser hub"),
    ("save-pgn", "Save current game as PGN"),
    ("copy-fen", "Copy current FEN to clipboard"),
    ("rematch", "Rematch the current opponent"),
    ("resign", "Resign the current game"),
    ("lobby", "Return to the lobby"),
    ("quit", "Quit the application"),
];

impl PaletteModel {
    pub fn open(&mut self) {
        self.open = true;
        self.input.clear();
        self.cursor = 0;
        self.error = None;
        self.rebuild();
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn rebuild(&mut self) {
        let q = self.input.to_ascii_lowercase();
        self.filtered = COMMANDS
            .iter()
            .enumerate()
            .filter(|(_, (cmd, _))| cmd.to_ascii_lowercase().contains(&q))
            .map(|(i, (cmd, _))| (i, *cmd))
            .collect();
        if self.cursor >= self.filtered.len() {
            self.cursor = self.filtered.len().saturating_sub(1);
        }
    }

    pub fn input_char(&mut self, c: char) {
        self.input.insert(self.cursor, c);
        self.cursor += 1;
        self.rebuild();
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            self.input.remove(self.cursor - 1);
            self.cursor -= 1;
            self.rebuild();
        }
    }

    pub fn delete(&mut self) {
        if self.cursor < self.input.len() {
            self.input.remove(self.cursor);
            self.rebuild();
        }
    }

    pub fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.input.len());
    }

    pub fn up(&mut self) {
        if !self.filtered.is_empty() {
            self.cursor = self.cursor.saturating_sub(1) % self.filtered.len();
        }
    }

    pub fn down(&mut self) {
        if !self.filtered.is_empty() {
            self.cursor = (self.cursor + 1) % self.filtered.len();
        }
    }

    pub fn selected_command(&self) -> Option<&str> {
        self.filtered.get(self.cursor).map(|(_, cmd)| *cmd)
    }
}

/// Render the command palette modal.
pub fn render_palette(buf: &mut Buffer, area: Rect, model: &PaletteModel, theme: &UiPalette) {
    let w = u16::min(70, area.width.saturating_sub(4));
    let h = u16::min(14, area.height.saturating_sub(4));
    let x = area.left() + (area.width.saturating_sub(w)) / 2;
    let y = area.top() + (area.height.saturating_sub(h)) / 2;
    let rect = Rect {
        x,
        y,
        width: w,
        height: h,
    };

    Clear.render(rect, buf);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " command palette ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
        .padding(Padding::horizontal(1));
    let inner = block.inner(rect);
    block.render(rect, buf);

    // Input line.
    let input_line = Line::from(vec![
        Span::styled(
            "> ",
            theme
                .style(Role::Warn)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ),
        Span::styled(&model.input, theme.style(Role::Fg)),
        Span::styled(
            " ".repeat((inner.width as usize).saturating_sub(model.input.len() + 2)),
            theme.style(Role::Muted),
        ),
    ]);
    let input_rect = Rect {
        x: inner.left(),
        y: inner.top(),
        width: inner.width,
        height: 1,
    };
    input_line.render(input_rect, buf);

    // Cursor position (visual only — terminal cursor handled by runtime).
    let _ = model.cursor;

    // Filtered command list.
    let mut yy = inner.top() + 1;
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

    if model.filtered.is_empty() {
        emit(
            buf,
            &mut yy,
            inner,
            Line::from(Span::styled("  no matches", theme.style(Role::Muted))),
        );
    } else {
        let start = if model.cursor >= 5 {
            model.cursor - 5
        } else {
            0
        };
        let end = (start + 10).min(model.filtered.len());
        for i in start..end {
            let (orig_idx, cmd) = model.filtered[i];
            let selected = i == model.cursor;
            let base = if selected {
                theme
                    .style(Role::Accent)
                    .add_modifier(ratatui::style::Modifier::BOLD)
            } else {
                theme.style(Role::Fg)
            };
            let desc = COMMANDS[orig_idx].1;
            let prefix = if selected { "▸ " } else { "  " };
            let mut spans: Vec<Span> = vec![Span::styled(prefix, base), Span::styled(cmd, base)];
            let gap =
                (inner.width as usize).saturating_sub(prefix.len() + cmd.len() + 2 + desc.len());
            if gap > 0 {
                spans.push(Span::styled(" ".repeat(gap), theme.style(Role::Muted)));
            }
            spans.push(Span::styled(desc, theme.style(Role::Muted)));
            emit(buf, &mut yy, inner, Line::from(spans));
        }
    }

    // Error or hint.
    if let Some(err) = &model.error {
        emit(
            buf,
            &mut yy,
            inner,
            Line::from(Span::styled(format!("  {err}"), theme.style(Role::Error))),
        );
    } else {
        emit(
            buf,
            &mut yy,
            inner,
            Line::from(vec![
                Span::styled("  ↑/↓ ", theme.style(Role::Highlight)),
                Span::styled("select  ", theme.style(Role::Muted)),
                Span::styled("Enter ", theme.style(Role::Highlight)),
                Span::styled("execute  ", theme.style(Role::Muted)),
                Span::styled("Esc ", theme.style(Role::Highlight)),
                Span::styled("close", theme.style(Role::Muted)),
            ]),
        );
    }
}
