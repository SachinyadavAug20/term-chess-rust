//! Centralized 24-bit TrueColor design-system palette with graceful 256/16-color
//! and monochrome fallbacks. All UI chrome (lobby, match, overlays) draws from
//! this single `UiPalette` so the application feels like one cohesive surface.
//!
//! Colour capability detection honours `NO_COLOR`, `COLORTERM`,
//! `KITTY_WINDOW_ID`, `WT_SESSION`, `TERM_PROGRAM`, and `TERM`.

use crate::config::ColorChoice;
use ratatui::style::{Color, Style};
use std::env;

/// Semantic styling roles mapped to `UiPalette` tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Primary text on the canvas background.
    Fg,
    /// Secondary text (descriptions, subtitles).
    Secondary,
    /// Hints, dividers, disabled items.
    Muted,
    /// Solid canvas backdrop.
    Bg,
    /// Elevated panel / card surface.
    Surface,
    /// Focused list row / active card background.
    Highlight,
    /// Unfocused panel borders.
    Border,
    /// Focused panel / active input border.
    BorderFocus,
    /// Primary accent (selection marker, brand mark, keycaps).
    Accent,
    /// Connected / your turn.
    Success,
    /// Reconnecting / thinking.
    Warn,
    /// Offline error / check / invalid code.
    Error,
    /// Cursor / interactive marker.
    Cursor,
}

/// The unified design-system palette. Every colour is a solid, named token —
/// zero gradients, zero rainbow clutter.
#[derive(Debug, Clone)]
pub struct UiPalette {
    pub bg_canvas: Color,      // #0D1017 main terminal backdrop
    pub bg_surface: Color,     // #151922 cards, panels, modals
    pub bg_highlight: Color,   // #1F2633 focused row / active card
    pub border_muted: Color,   // #2A3142 unfocused panel borders
    pub border_active: Color,  // #F59E0B focused panel / active input
    pub text_primary: Color,   // #ECEFF4 titles, primary labels
    pub text_secondary: Color, // #9CA3AF descriptions, subtitles
    pub text_muted: Color,     // #5B6478 hints, dividers, disabled items
    pub accent: Color,         // #F59E0B warm amber / gold accent
    pub status_ok: Color,      // #22C55E connected / your turn
    pub status_warn: Color,    // #F59E0B reconnecting / thinking
    pub status_err: Color,     // #EF4444 offline error / check / invalid
    /// Colour capability this palette was built for.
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

impl UiPalette {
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

    /// Returns true if this palette was built for 24-bit TrueColor.
    pub fn supports_truecolor(&self) -> bool {
        matches!(self.capacity, ColorCapability::TrueColor)
    }

    /// Monochrome fallback — respects NO_COLOR / disabled color.
    pub fn mono() -> Self {
        Self {
            bg_canvas: Color::Reset,
            bg_surface: Color::Reset,
            bg_highlight: Color::Reset,
            border_muted: Color::Reset,
            border_active: Color::Reset,
            text_primary: Color::White,
            text_secondary: Color::White,
            text_muted: Color::DarkGray,
            accent: Color::White,
            status_ok: Color::White,
            status_warn: Color::White,
            status_err: Color::White,
            capacity: ColorCapability::Mono,
        }
    }

    /// 24-bit TrueColor palette (Linear / Tokyo-Night minimal surface scale).
    pub fn color() -> Self {
        Self {
            bg_canvas: Color::Rgb(0x0D, 0x10, 0x17),
            bg_surface: Color::Rgb(0x15, 0x19, 0x22),
            bg_highlight: Color::Rgb(0x1F, 0x26, 0x33),
            border_muted: Color::Rgb(0x2A, 0x31, 0x42),
            border_active: Color::Rgb(0xF5, 0x9E, 0x0B),
            text_primary: Color::Rgb(0xEC, 0xEF, 0xF4),
            text_secondary: Color::Rgb(0x9C, 0xA3, 0xAF),
            text_muted: Color::Rgb(0x5B, 0x64, 0x78),
            accent: Color::Rgb(0xF5, 0x9E, 0x0B),
            status_ok: Color::Rgb(0x22, 0xC5, 0x5E),
            status_warn: Color::Rgb(0xF5, 0x9E, 0x0B),
            status_err: Color::Rgb(0xEF, 0x44, 0x44),
            capacity: ColorCapability::TrueColor,
        }
    }

    /// 256-colour fallback palette (approximates the TrueColor theme).
    pub fn ansi256() -> Self {
        Self {
            bg_canvas: Color::Indexed(234),
            bg_surface: Color::Indexed(235),
            bg_highlight: Color::Indexed(236),
            border_muted: Color::Indexed(240),
            border_active: Color::Indexed(208),
            text_primary: Color::Indexed(255),
            text_secondary: Color::Indexed(247),
            text_muted: Color::Indexed(245),
            accent: Color::Indexed(208),
            status_ok: Color::Indexed(41),
            status_warn: Color::Indexed(208),
            status_err: Color::Indexed(203),
            capacity: ColorCapability::Ansi256,
        }
    }

    /// 16-colour fallback palette.
    pub fn ansi16() -> Self {
        Self {
            bg_canvas: Color::Reset,
            bg_surface: Color::Reset,
            bg_highlight: Color::Reset,
            border_muted: Color::DarkGray,
            border_active: Color::Yellow,
            text_primary: Color::White,
            text_secondary: Color::Gray,
            text_muted: Color::Gray,
            accent: Color::Yellow,
            status_ok: Color::Green,
            status_warn: Color::Yellow,
            status_err: Color::Red,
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

    /// Map an RGB triple into this palette's capability.
    pub fn rgb(&self, (r, g, b): (u8, u8, u8)) -> Color {
        match self.capacity {
            ColorCapability::TrueColor => Color::Rgb(r, g, b),
            ColorCapability::Ansi256 => Color::Indexed(rgb_to_ansi256(r, g, b)),
            ColorCapability::Ansi16 => Color::Reset,
            ColorCapability::Mono => Color::Reset,
        }
    }

    /// Resolve a semantic role to a `ratatui` style.
    pub fn style(&self, role: Role) -> Style {
        let (fg, bg) = match role {
            Role::Fg => (self.text_primary, self.bg_canvas),
            Role::Secondary => (self.text_secondary, self.bg_canvas),
            Role::Muted => (self.text_muted, self.bg_canvas),
            Role::Bg => (self.text_primary, self.bg_canvas),
            Role::Surface => (self.text_primary, self.bg_surface),
            Role::Highlight => (self.text_primary, self.bg_highlight),
            Role::Border => (self.border_muted, self.bg_canvas),
            Role::BorderFocus => (self.border_active, self.bg_canvas),
            Role::Accent => (self.accent, self.bg_canvas),
            Role::Success => (self.status_ok, self.bg_canvas),
            Role::Warn => (self.status_warn, self.bg_canvas),
            Role::Error => (self.status_err, self.bg_canvas),
            Role::Cursor => (self.accent, self.bg_canvas),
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

/// Hot-swappable board skins, cycled with `s`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoardSkin {
    #[default]
    TournamentGreen,
    WalnutWood,
    MidnightSlate,
    HighContrastMono,
}

impl BoardSkin {
    pub const ALL: [BoardSkin; 4] = [
        BoardSkin::TournamentGreen,
        BoardSkin::WalnutWood,
        BoardSkin::MidnightSlate,
        BoardSkin::HighContrastMono,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn name(self) -> &'static str {
        match self {
            BoardSkin::TournamentGreen => "Tournament Green",
            BoardSkin::WalnutWood => "Walnut Wood",
            BoardSkin::MidnightSlate => "Midnight Slate",
            BoardSkin::HighContrastMono => "High-Contrast Mono",
        }
    }

    pub fn palette(self) -> BoardPalette {
        use BoardSkin::*;
        match self {
            TournamentGreen => BoardPalette {
                light: (0xD2, 0xBC, 0x96),
                dark: (0x4E, 0x6E, 0x4A),
                cursor: (0xFA, 0xCC, 0x15),
                selected: (0xF5, 0x9E, 0x0B),
                legal_empty: (0x22, 0xC5, 0x5E),
                legal_capture: (0xEF, 0x44, 0x44),
                last_move_light: (0xE6, 0xD6, 0xA8),
                last_move_dark: (0x6E, 0x8A, 0x5A),
                check: (0xEF, 0x44, 0x44),
                flash: (0xF5, 0x9E, 0x0B),
            },
            WalnutWood => BoardPalette {
                light: (0xE8, 0xC9, 0x9B),
                dark: (0x8B, 0x5A, 0x2B),
                cursor: (0xF5, 0x9E, 0x0B),
                selected: (0xD9, 0x77, 0x06),
                legal_empty: (0x22, 0xC5, 0x5E),
                legal_capture: (0xEF, 0x44, 0x44),
                last_move_light: (0xF0, 0xDA, 0xAE),
                last_move_dark: (0xA9, 0x76, 0x44),
                check: (0xEF, 0x44, 0x44),
                flash: (0xF5, 0x9E, 0x0B),
            },
            MidnightSlate => BoardPalette {
                light: (0x94, 0xA3, 0xB8),
                dark: (0x33, 0x41, 0x55),
                cursor: (0x38, 0xBD, 0xF8),
                selected: (0x0E, 0xA5, 0xE9),
                legal_empty: (0x22, 0xC5, 0x5E),
                legal_capture: (0xF4, 0x3F, 0x5E),
                last_move_light: (0x6B, 0x8A, 0xA8),
                last_move_dark: (0x2A, 0x3B, 0x50),
                check: (0xF4, 0x3F, 0x5E),
                flash: (0x38, 0xBD, 0xF8),
            },
            HighContrastMono => BoardPalette {
                light: (0xE4, 0xE4, 0xE7),
                dark: (0x52, 0x52, 0x5B),
                cursor: (0xFA, 0xCC, 0x15),
                selected: (0xF5, 0x9E, 0x0B),
                legal_empty: (0x22, 0xC5, 0x5E),
                legal_capture: (0xEF, 0x44, 0x44),
                last_move_light: (0xC8, 0xC8, 0xCE),
                last_move_dark: (0x6E, 0x6E, 0x78),
                check: (0xEF, 0x44, 0x44),
                flash: (0xFA, 0xCC, 0x15),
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
pub const BOARD_LIGHT: (u8, u8, u8) = (0xD2, 0xBC, 0x96);
pub const BOARD_DARK: (u8, u8, u8) = (0x4E, 0x6E, 0x4A);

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
