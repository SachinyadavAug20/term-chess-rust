//! Colour palette. Honours `NO_COLOR` / `TERMCHESS_COLOR` via
//! `config::ColorChoice`. UI modules never mutate the model.

use crate::config::ColorChoice;
use ratatui::style::{Color, Style};

/// A theme maps semantic roles to `ratatui` styles.
#[derive(Debug, Clone)]
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub accent: Color,
    pub success: Color,
    pub warn: Color,
    pub error: Color,
    pub muted: Color,
    pub highlight: Color,
    pub cursor: Color,
}

impl Theme {
    pub fn mono() -> Self {
        Self {
            bg: Color::Reset,
            fg: Color::White,
            accent: Color::White,
            success: Color::White,
            warn: Color::White,
            error: Color::White,
            muted: Color::DarkGray,
            highlight: Color::White,
            cursor: Color::White,
        }
    }

    pub fn color() -> Self {
        Self {
            bg: Color::Reset,
            fg: Color::White,
            accent: Color::Cyan,
            success: Color::Green,
            warn: Color::Yellow,
            error: Color::Red,
            muted: Color::Gray,
            highlight: Color::Magenta,
            cursor: Color::Black,
        }
    }

    pub fn from_config(color: ColorChoice, ascii: bool) -> Self {
        let _ = ascii; // glyph choice lives in widgets; theme is colour only.
        if color == ColorChoice::Never {
            Self::mono()
        } else {
            Self::color()
        }
    }

    pub fn style(&self, role: Role) -> Style {
        let (fg, bg) = match role {
            Role::Bg => (self.fg, self.bg),
            Role::Fg => (self.fg, self.bg),
            Role::Accent => (self.accent, self.bg),
            Role::Success => (self.success, self.bg),
            Role::Warn => (self.warn, self.bg),
            Role::Error => (self.error, self.bg),
            Role::Muted => (self.muted, self.bg),
            Role::Highlight => (self.highlight, self.bg),
            Role::Cursor => (self.cursor, self.bg),
        };
        Style::new().fg(fg).bg(bg)
    }
}

/// Semantic styling roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Bg,
    Fg,
    Accent,
    Success,
    Warn,
    Error,
    Muted,
    Highlight,
    Cursor,
}
