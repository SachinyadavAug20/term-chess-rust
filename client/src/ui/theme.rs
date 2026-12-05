//! Centralized 24-bit TrueColor theme palette.
//! Respects `NO_COLOR` / `TERMCHESS_COLOR` via `config::ColorChoice`.
//! Falls back to monochrome/default terminal colors when color is disabled.

use crate::config::ColorChoice;
use ratatui::style::{Color, Style};
use std::env;

/// Semantic styling roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Bg,
    Surface,
    Border,
    BorderFocus,
    Fg,
    Muted,
    Accent,
    Success,
    Warn,
    Error,
    Highlight,
    Cursor,
}

/// A theme maps semantic roles to TrueColor `ratatui` styles.
#[derive(Debug, Clone)]
pub struct Theme {
    pub bg: Color,
    pub surface: Color,
    pub border: Color,
    pub border_focus: Color,
    pub fg: Color,
    pub muted: Color,
    pub accent: Color,
    pub success: Color,
    pub warn: Color,
    pub error: Color,
    pub highlight: Color,
    pub cursor: Color,
}

impl Theme {
    /// Detect terminal color capability from environment variables.
    /// Returns true if 24-bit TrueColor should be used.
    pub fn supports_truecolor() -> bool {
        if env::var("NO_COLOR").is_ok() {
            return false;
        }
        if env::var("WT_SESSION").is_ok() {
            return true; // Windows Terminal supports TrueColor
        }
        if env::var("KITTY_WINDOW_ID").is_ok() {
            return true; // Kitty supports TrueColor
        }
        if let Ok(term) = env::var("TERM_PROGRAM") {
            matches!(term.as_str(), "iTerm.app" | "WezTerm" | "Apple_Terminal")
        } else if let Ok(term) = env::var("TERM") {
            matches!(
                term.as_str(),
                "xterm-256color"
                    | "xterm-truecolor"
                    | "screen-256color"
                    | "tmux-256color"
                    | "alacritty"
                    | "ghostty"
                    | "kitty"
            )
        } else {
            false
        }
    }

    /// Monochrome fallback — respects NO_COLOR / disabled color.
    pub fn mono() -> Self {
        Self {
            bg: Color::Reset,
            surface: Color::Reset,
            border: Color::Reset,
            border_focus: Color::Reset,
            fg: Color::White,
            muted: Color::DarkGray,
            accent: Color::White,
            success: Color::White,
            warn: Color::White,
            error: Color::White,
            highlight: Color::White,
            cursor: Color::White,
        }
    }

    /// 24-bit TrueColor palette.
    pub fn color() -> Self {
        Self {
            bg: Color::Rgb(0x18, 0x18, 0x1B),           // deep charcoal canvas
            surface: Color::Rgb(0x22, 0x22, 0x28),      // elevated panel surface
            border: Color::Rgb(0x3F, 0x3F, 0x46),       // crisp muted border
            border_focus: Color::Rgb(0xF5, 0x9E, 0x0B), // warm amber focus border
            fg: Color::Rgb(0xFA, 0xFA, 0xFA),           // primary text
            muted: Color::Rgb(0xA1, 0xA1, 0xAA),        // secondary hints
            accent: Color::Rgb(0xF5, 0x9E, 0x0B),       // warm amber accent
            success: Color::Rgb(0x22, 0xC5, 0x5E),      // green / online / your turn
            warn: Color::Rgb(0xF5, 0x9E, 0x0B),         // amber / searching
            error: Color::Rgb(0xEF, 0x44, 0x44),        // crimson / check / error
            highlight: Color::Rgb(0xFA, 0xCC, 0x15),    // bright gold cursor
            cursor: Color::Rgb(0xFA, 0xCC, 0x15),       // bright gold cursor
        }
    }

    pub fn from_config(color: ColorChoice, _ascii: bool) -> Self {
        if color == ColorChoice::Never {
            Self::mono()
        } else if color == ColorChoice::Always || Self::supports_truecolor() {
            Self::color()
        } else {
            Self::mono()
        }
    }

    pub fn style(&self, role: Role) -> Style {
        let (fg, bg) = match role {
            Role::Bg => (self.fg, self.bg),
            Role::Surface => (self.fg, self.surface),
            Role::Border => (self.border, self.bg),
            Role::BorderFocus => (self.border_focus, self.bg),
            Role::Fg => (self.fg, self.bg),
            Role::Muted => (self.muted, self.bg),
            Role::Accent => (self.accent, self.bg),
            Role::Success => (self.success, self.bg),
            Role::Warn => (self.warn, self.bg),
            Role::Error => (self.error, self.bg),
            Role::Highlight => (self.highlight, self.bg),
            Role::Cursor => (self.cursor, self.bg),
        };
        Style::new().fg(fg).bg(bg)
    }
}

/// Legend badge colors for the six champions.
pub const LEGEND_COLORS: &[(u8, u8, u8)] = &[
    (0xEF, 0x44, 0x44), // Tal    — crimson
    (0x14, 0xB8, 0xA6), // Karpov — slate-teal
    (0xEA, 0xB3, 0x08), // Fischer — gold
    (0x22, 0xC5, 0x5E), // Carlsen — emerald
    (0xF9, 0x73, 0x16), // Anand — orange
    (0xA8, 0x55, 0xF7), // Morphy — violet
];

/// Chessboard square colors (classic tournament contrast).
pub const BOARD_LIGHT: (u8, u8, u8) = (0xC9, 0xB2, 0x8B); // warm tan
pub const BOARD_DARK: (u8, u8, u8) = (0x4E, 0x6E, 0x4A); // deep forest green

/// Board highlight colors.
pub const BOARD_CURSOR: (u8, u8, u8) = (0xFA, 0xCC, 0x15); // bright gold
pub const BOARD_SELECTED: (u8, u8, u8) = (0xF5, 0x9E, 0x0B); // warm amber
pub const BOARD_LEGAL_EMPTY: (u8, u8, u8) = (0x10, 0xB9, 0x81); // emerald dot
pub const BOARD_LEGAL_CAPTURE: (u8, u8, u8) = (0xDC, 0x26, 0x26); // crimson ring
pub const BOARD_LAST_MOVE_LIGHT: (u8, u8, u8) = (0xC8, 0xB9, 0x68); // warm olive
pub const BOARD_LAST_MOVE_DARK: (u8, u8, u8) = (0x7E, 0x8F, 0x4E); // ochre
pub const BOARD_CHECK: (u8, u8, u8) = (0xDC, 0x26, 0x26); // solid crimson
pub const BOARD_FLASH: (u8, u8, u8) = (0xF5, 0x9E, 0x0B); // amber flash for moves

/// Piece sprite colors for 2.5D block-art.
pub const PIECE_WHITE_BODY: (u8, u8, u8) = (0xFF, 0xFF, 0xFF); // bright ivory
pub const PIECE_WHITE_SHADOW: (u8, u8, u8) = (0xD4, 0xD4, 0xD8); // warm light-gray shadow
pub const PIECE_BLACK_BODY: (u8, u8, u8) = (0x11, 0x11, 0x11); // deep obsidian
pub const PIECE_BLACK_RIM: (u8, u8, u8) = (0x3F, 0x3F, 0x46); // slate highlight rim

/// Piece material values (kind index 0-5 = pawn..king -> value).
pub const PIECE_MATERIAL: [u32; 6] = [1, 3, 3, 5, 9, 0]; // pawn, knight, bishop, rook, queen, king
