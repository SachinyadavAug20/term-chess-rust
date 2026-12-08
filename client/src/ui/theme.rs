//! Centralized 24-bit TrueColor theme palette with graceful 256/16-color and
//! monochrome fallbacks. Also defines the hot-swappable board skins cycled
//! with `s` on the match screen.
//!
//! Colour capability detection honours `NO_COLOR`, `COLORTERM`,
//! `KITTY_WINDOW_ID`, `WT_SESSION`, `TERM_PROGRAM`, and `TERM`.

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

/// A theme maps semantic roles to `ratatui` styles.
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
    /// Colour capability this palette was built for. Board skins use it to
    /// degrade their TrueColor RGBs to 256/16-colour or monochrome.
    pub capacity: ColorCapability,
}

/// Terminal colour capability, used to choose the richest safe palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorCapability {
    TrueColor,
    Ansi256,
    Ansi16,
    Mono,
}

impl Theme {
    /// Detect terminal colour capability from environment variables.
    pub fn detect() -> ColorCapability {
        if env::var("NO_COLOR").is_ok() {
            return ColorCapability::Mono;
        }
        if let Ok(ct) = env::var("COLORTERM") {
            let ct = ct.to_ascii_lowercase();
            if ct.contains("truecolor") || ct.contains("24bit") {
                return ColorCapability::TrueColor;
            }
        }
        // Known TrueColor terminals.
        if env::var("KITTY_WINDOW_ID").is_ok() || env::var("WT_SESSION").is_ok() {
            return ColorCapability::TrueColor;
        }
        if let Ok(term_program) = env::var("TERM_PROGRAM") {
            if matches!(
                term_program.as_str(),
                "iTerm.app" | "WezTerm" | "Apple_Terminal" | "vscode" | "ghostty"
            ) {
                return ColorCapability::TrueColor;
            }
        }
        match env::var("TERM") {
            Ok(term) => {
                let term = term.to_ascii_lowercase();
                if term.contains("direct") || term.contains("truecolor") || term == "alacritty" {
                    ColorCapability::TrueColor
                } else if term.contains("256color") {
                    ColorCapability::Ansi256
                } else if term == "dumb" || term.is_empty() {
                    ColorCapability::Mono
                } else {
                    ColorCapability::Ansi16
                }
            }
            Err(_) => ColorCapability::Mono,
        }
    }

    /// Returns true if 24-bit TrueColor should be used.
    pub fn supports_truecolor() -> bool {
        matches!(Self::detect(), ColorCapability::TrueColor)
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
            capacity: ColorCapability::Mono,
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
            capacity: ColorCapability::TrueColor,
        }
    }

    /// 256-colour fallback palette (approximates the TrueColor theme).
    pub fn ansi256() -> Self {
        Self {
            bg: Color::Indexed(234),
            surface: Color::Indexed(235),
            border: Color::Indexed(240),
            border_focus: Color::Indexed(208),
            fg: Color::Indexed(255),
            muted: Color::Indexed(247),
            accent: Color::Indexed(208),
            success: Color::Indexed(41),
            warn: Color::Indexed(208),
            error: Color::Indexed(203),
            highlight: Color::Indexed(220),
            cursor: Color::Indexed(220),
            capacity: ColorCapability::Ansi256,
        }
    }

    /// 16-colour fallback palette.
    pub fn ansi16() -> Self {
        Self {
            bg: Color::Reset,
            surface: Color::Reset,
            border: Color::DarkGray,
            border_focus: Color::Yellow,
            fg: Color::White,
            muted: Color::Gray,
            accent: Color::Yellow,
            success: Color::Green,
            warn: Color::Yellow,
            error: Color::Red,
            highlight: Color::Yellow,
            cursor: Color::Yellow,
            capacity: ColorCapability::Ansi16,
        }
    }

    pub fn from_config(color: ColorChoice, _ascii: bool) -> Self {
        match color {
            ColorChoice::Never => Self::mono(),
            ColorChoice::Always => Self::color(),
            ColorChoice::Auto => match Self::detect() {
                ColorCapability::TrueColor => Self::color(),
                ColorCapability::Ansi256 => Self::ansi256(),
                ColorCapability::Ansi16 => Self::ansi16(),
                ColorCapability::Mono => Self::mono(),
            },
        }
    }

    /// Map an RGB triple into this theme's capability.
    pub fn rgb(&self, (r, g, b): (u8, u8, u8)) -> Color {
        match self.capacity {
            ColorCapability::TrueColor => Color::Rgb(r, g, b),
            ColorCapability::Ansi256 => Color::Indexed(rgb_to_ansi256(r, g, b)),
            ColorCapability::Ansi16 => Color::Reset,
            ColorCapability::Mono => Color::Reset,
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

/// Nearest xterm-256 index for an RGB triple (6x6x6 cube + grey ramp).
fn rgb_to_ansi256(r: u8, g: u8, b: u8) -> u8 {
    let q = |v: u8| -> u8 { ((v as u16 * 5) / 255) as u8 };
    if q(r) == q(g) && q(g) == q(b) {
        let level = q(r);
        return if level == 0 { 16 } else { 231 + level };
    }
    16 + 36 * q(r) + 6 * q(g) + q(b)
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

/// Hot-swappable board skins, cycled with `s`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoardSkin {
    #[default]
    TournamentGreen,
    WalnutClassic,
    TokyoNightSlate,
    CatppuccinMacchiato,
}

impl BoardSkin {
    pub const ALL: [BoardSkin; 4] = [
        BoardSkin::TournamentGreen,
        BoardSkin::WalnutClassic,
        BoardSkin::TokyoNightSlate,
        BoardSkin::CatppuccinMacchiato,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn name(self) -> &'static str {
        match self {
            BoardSkin::TournamentGreen => "Tournament Green",
            BoardSkin::WalnutClassic => "Walnut Classic",
            BoardSkin::TokyoNightSlate => "Tokyo Night Slate",
            BoardSkin::CatppuccinMacchiato => "Catppuccin Macchiato",
        }
    }

    pub fn palette(self) -> BoardPalette {
        use BoardSkin::*;
        match self {
            TournamentGreen => BoardPalette {
                light: (0xEB, 0xEC, 0xD0),
                dark: (0x73, 0x95, 0x52),
                cursor: (0xFA, 0xCC, 0x15),
                selected: (0xF5, 0x9E, 0x0B),
                legal_empty: (0x22, 0xC5, 0x5E),
                legal_capture: (0xEF, 0x44, 0x44),
                last_move_light: (0xF6, 0xF6, 0x69),
                last_move_dark: (0xBB, 0xCB, 0x44),
                check: (0xEF, 0x44, 0x44),
                flash: (0xF5, 0x9E, 0x0B),
            },
            WalnutClassic => BoardPalette {
                light: (0xF0, 0xD9, 0xB5),
                dark: (0xB5, 0x88, 0x63),
                cursor: (0xF2, 0xC0, 0x4D),
                selected: (0xD9, 0x7A, 0x1F),
                legal_empty: (0x2E, 0xA0, 0x43),
                legal_capture: (0xC9, 0x2A, 0x2A),
                last_move_light: (0xE8, 0xD0, 0x8A),
                last_move_dark: (0xA5, 0x7A, 0x4A),
                check: (0xC9, 0x2A, 0x2A),
                flash: (0xE0, 0x9A, 0x35),
            },
            TokyoNightSlate => BoardPalette {
                light: (0xC0, 0xCA, 0xF5),
                dark: (0x3B, 0x42, 0x61),
                cursor: (0x7A, 0xA2, 0xF7),
                selected: (0xBB, 0x9A, 0xF7),
                legal_empty: (0x9E, 0xCE, 0x6A),
                legal_capture: (0xF7, 0x76, 0x8E),
                last_move_light: (0x7D, 0xA6, 0xF7),
                last_move_dark: (0x54, 0x5C, 0x7E),
                check: (0xDB, 0x4B, 0x4B),
                flash: (0xE0, 0xAF, 0x68),
            },
            CatppuccinMacchiato => BoardPalette {
                light: (0xCA, 0xD3, 0xF5),
                dark: (0x49, 0x4D, 0x64),
                cursor: (0xF4, 0xDB, 0x4C),
                selected: (0xC6, 0xA0, 0xF6),
                legal_empty: (0xA6, 0xDA, 0x95),
                legal_capture: (0xED, 0x87, 0x96),
                last_move_light: (0x8A, 0xAD, 0xF4),
                last_move_dark: (0x5B, 0x60, 0x78),
                check: (0xED, 0x87, 0x96),
                flash: (0xF5, 0xA7, 0x42),
            },
        }
    }
}

/// RGB palette for a board skin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardPalette {
    pub light: (u8, u8, u8),
    pub dark: (u8, u8, u8),
    pub cursor: (u8, u8, u8),
    pub selected: (u8, u8, u8),
    pub legal_empty: (u8, u8, u8),
    pub legal_capture: (u8, u8, u8),
    pub last_move_light: (u8, u8, u8),
    pub last_move_dark: (u8, u8, u8),
    pub check: (u8, u8, u8),
    pub flash: (u8, u8, u8),
}

/// Default board colours (Tournament Green) retained for callers that only
/// need a square background without a full skin.
pub const BOARD_LIGHT: (u8, u8, u8) = (0xEB, 0xEC, 0xD0);
pub const BOARD_DARK: (u8, u8, u8) = (0x73, 0x95, 0x52);

/// Backwards-compatible default highlight colours.
pub const BOARD_CURSOR: (u8, u8, u8) = (0xFA, 0xCC, 0x15);
pub const BOARD_SELECTED: (u8, u8, u8) = (0xF5, 0x9E, 0x0B);
pub const BOARD_LEGAL_EMPTY: (u8, u8, u8) = (0x22, 0xC5, 0x5E);
pub const BOARD_LEGAL_CAPTURE: (u8, u8, u8) = (0xEF, 0x44, 0x44);
pub const BOARD_LAST_MOVE_LIGHT: (u8, u8, u8) = (0xF6, 0xF6, 0x69);
pub const BOARD_LAST_MOVE_DARK: (u8, u8, u8) = (0xBB, 0xCB, 0x44);
pub const BOARD_CHECK: (u8, u8, u8) = (0xEF, 0x44, 0x44);
pub const BOARD_FLASH: (u8, u8, u8) = (0xF5, 0x9E, 0x0B);

/// Piece sprite colors for 2.5D block-art.
pub const PIECE_WHITE_BODY: (u8, u8, u8) = (0xFF, 0xFF, 0xFF); // bright ivory
pub const PIECE_WHITE_SHADOW: (u8, u8, u8) = (0xD4, 0xD4, 0xD8); // warm light-gray shadow
pub const PIECE_BLACK_BODY: (u8, u8, u8) = (0x11, 0x11, 0x11); // deep obsidian
pub const PIECE_BLACK_RIM: (u8, u8, u8) = (0x3F, 0x3F, 0x46); // slate highlight rim

/// Piece material values (kind index 0-5 = pawn..king -> value).
pub const PIECE_MATERIAL: [u32; 6] = [1, 3, 3, 5, 9, 0]; // pawn, knight, bishop, rook, queen, king
