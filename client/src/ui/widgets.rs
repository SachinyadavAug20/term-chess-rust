//! Shared UI widgets and helpers. Render-only: take a model slice and a
//! `ratatui::Buffer`, never mutate `Model`.

use crate::ui::theme::UiPalette;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Text;
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

/// Glyph sets: unicode or ascii.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphSet {
    Unicode,
    Ascii,
}

impl GlyphSet {
    pub fn from_config(ascii: bool) -> Self {
        if ascii {
            GlyphSet::Ascii
        } else {
            GlyphSet::Unicode
        }
    }

    pub fn spinner(self, tick: u64) -> char {
        match self {
            GlyphSet::Unicode => "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"
                .chars()
                .nth((tick % 10) as usize)
                .unwrap_or(' '),
            GlyphSet::Ascii => "|/-\\".chars().nth((tick % 4) as usize).unwrap_or('|'),
        }
    }

    pub fn dot(self) -> &'static str {
        match self {
            GlyphSet::Unicode => "●",
            GlyphSet::Ascii => "*",
        }
    }

    pub fn ring(self) -> &'static str {
        match self {
            GlyphSet::Unicode => "○",
            GlyphSet::Ascii => "o",
        }
    }

    pub fn check(self) -> &'static str {
        match self {
            GlyphSet::Unicode => "✓",
            GlyphSet::Ascii => "x",
        }
    }
}

/// Render a titled block frame into `area`, returning the inner area.
pub fn frame(buf: &mut Buffer, area: Rect, title: Option<&str>, style: Style) -> Rect {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(style)
        .title(title.unwrap_or(""))
        .title_style(style);
    let inner = block.inner(area);
    block.render(area, buf);
    inner
}

/// Render centered text within `area`.
pub fn centered(buf: &mut Buffer, area: Rect, text: &str, style: Style) {
    let paragraph = Paragraph::new(Text::raw(text)).style(style);
    paragraph.render(area, buf);
}

/// Constraints helper: split vertically into header/body/footer.
pub fn layout_3(area: Rect) -> (Rect, Rect, Rect) {
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area);
    (areas[0], areas[1], areas[2])
}

/// Wrap text to fit a width, returning lines.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            if line.is_empty() {
                line = word.to_string();
            } else if line.len() + 1 + word.len() <= width {
                line.push(' ');
                line.push_str(word);
            } else {
                lines.push(line);
                line = word.to_string();
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

pub fn apply_theme(color: crate::config::ColorChoice, _ascii: bool) -> UiPalette {
    UiPalette::from_config(color, false)
}
