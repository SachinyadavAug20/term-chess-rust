//! 4-Tone Outlined TrueColor Staunton chess piece renderer using half-blocks
//! (U+2580 `▀`). Each terminal cell covers two sprite pixel rows:
//!   top    = sprite row `cy * 2`
//!   bottom = sprite row `cy * 2 + 1`
//!
//! Sprite palette codes:
//!   `.` → transparent (square background)
//!   `O` → 1px crisp dark outline
//!   `H` → top-left specular highlight
//!   `M` → main diffuse body
//!   `S` → bottom-right shadow / base bevel
//!
//! Cell render rule:
//!   - if top_rgb == bot_rgb: write `' '` with `bg = top_rgb`
//!   - else: write `'▀'` with `fg = top_rgb`, `bg = bot_rgb`
//!
//! Only `'▀'` and `' '` are ever emitted — `'▄'` is never used, which
//! eliminates inverted-block bugs permanently.
//!
//! On terminals without TrueColor capability the renderer falls back to a
//! clean centred Unicode glyph (with a grounded shadow row) or ASCII letters.
//!
//! Pieces are defined as exact 12×12, 10×10, and 8×8 pixel bitmaps (1:1, zero
//! scaling). Strict side/top/bottom padding keeps adjacent pieces from ever
//! colliding.

use crate::chess::board::{Color as ChessColor, Piece, PieceKind};
use crate::ui::sprites_16::{BISHOP_16, KING_16, KNIGHT_16, PAWN_16, QUEEN_16, ROOK_16};
use crate::ui::theme::UiPalette;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color as RtColor, Modifier, Style};

// ===== 4-tone piece palettes =====

#[derive(Debug, Clone, Copy)]
struct PiecePalette {
    outline: RtColor,   // O — 1px crisp dark outline
    highlight: RtColor, // H — top-left specular highlight
    midtone: RtColor,   // M — main diffuse body
    shadow: RtColor,    // S — bottom-right shadow / base bevel
}

/// White pieces: warm ivory Staunton.
const WHITE_PALETTE: PiecePalette = PiecePalette {
    outline: RtColor::Rgb(0x1E, 0x19, 0x16),
    highlight: RtColor::Rgb(0xFF, 0xFF, 0xFF),
    midtone: RtColor::Rgb(0xF5, 0xE6, 0xC8),
    shadow: RtColor::Rgb(0xC8, 0xA8, 0x76),
};

/// Black pieces: rich slate-indigo Staunton (shows internal detail instead of
/// a flat black blob).
const BLACK_PALETTE: PiecePalette = PiecePalette {
    outline: RtColor::Rgb(0x0B, 0x0C, 0x11),
    highlight: RtColor::Rgb(0x7A, 0x82, 0xA0),
    midtone: RtColor::Rgb(0x3D, 0x42, 0x5A),
    shadow: RtColor::Rgb(0x23, 0x26, 0x38),
};

fn palette_for(color: ChessColor) -> PiecePalette {
    match color {
        ChessColor::White => WHITE_PALETTE,
        ChessColor::Black => BLACK_PALETTE,
    }
}

/// Resolve a sprite palette code to a colour. `.` resolves to the square
/// background so transparent pixels blend into whatever is beneath the piece.
fn sprite_rgb(code: char, square_bg: RtColor, palette: PiecePalette) -> RtColor {
    match code {
        '.' => square_bg,
        'O' => palette.outline,
        'H' => palette.highlight,
        'M' => palette.midtone,
        'S' => palette.shadow,
        _ => square_bg,
    }
}

// ===== Exact sprites (1:1, zero scaling) =====

// Index convention (kind as usize): 0=pawn, 1=knight, 2=bishop, 3=rook,
// 4=queen, 5=king.

// Tier A — 12×12 pixels (12×6 tiles).
const PAWN_12: [&str; 12] = [
    "............",
    "............",
    "....OOOO....",
    "...OHHMSO...",
    "...OHMSSO...",
    "....OOOO....",
    "....OHSO....",
    "...OHMSSO...",
    "...OHMSSO...",
    "..OHHMMSSO..",
    "..OSSSSSSO..",
    "..OOOOOOOO..",
];
const KNIGHT_12: [&str; 12] = [
    "............",
    "....OOOO....",
    "...OHHMSO...",
    "..OHOMHMSO..",
    ".OHMMOHMSO..",
    ".OOOOOHMSO..",
    "....OHMSSO..",
    "...OHMMSSO..",
    "...OHMMSSO..",
    "..OHHMMSSO..",
    "..OSSSSSSO..",
    "..OOOOOOOO..",
];
const BISHOP_12: [&str; 12] = [
    ".....OO.....",
    "....OHHO....",
    "...OHHMSO...",
    "..OHHMOOSO..",
    "..OHMMOSSO..",
    "...OOHSSO...",
    "....OHSO....",
    "...OHMSSO...",
    "..OHHMMSSO..",
    ".OHHHMMMSSO.",
    ".OSSSSSSSSO.",
    ".OOOOOOOOOO.",
];
const ROOK_12: [&str; 12] = [
    "............",
    "............",
    "..OO.OO.OO..",
    "..OHMHMHMO..",
    "..OHHMMSSO..",
    "...OOHSOO...",
    "...OHMSSO...",
    "...OHMSSO...",
    "...OHMSSO...",
    "..OHHMMSSO..",
    "..OSSSSSSO..",
    "..OOOOOOOO..",
];
const QUEEN_12: [&str; 12] = [
    ".....OO.....",
    ".OO.OHHO.OO.",
    ".OHOOHMOOHO.",
    "..OHHMMMSO..",
    "..OOHMMSSO..",
    "...OOHMSO...",
    "...OHMSSO...",
    "...OHMSSO...",
    "..OHHMMSSO..",
    ".OHHHMMMSSO.",
    ".OSSSSSSSSO.",
    ".OOOOOOOOOO.",
];
const KING_12: [&str; 12] = [
    ".....OO.....",
    "...OOHHOO...",
    ".....OO.....",
    ".OOOOHHOOOO.",
    ".OHHMMMMSSO.",
    "..OOHMMSSO..",
    "...OOHMSO...",
    "...OHMSSO...",
    "..OHHMMSSO..",
    ".OHHHMMMSSO.",
    ".OSSSSSSSSO.",
    ".OOOOOOOOOO.",
];

const PIECES_12: [&[&str; 12]; 6] = [
    &PAWN_12, &KNIGHT_12, &BISHOP_12, &ROOK_12, &QUEEN_12, &KING_12,
];

// Tier B — 10×10 pixels (10×5 tiles).
const PAWN_10: [&str; 10] = [
    "..........",
    "..........",
    "....OO....",
    "...OHMSO..",
    "...OMSSO..",
    "....OO....",
    "...OHSO...",
    "..OHMMO...",
    "..OSSSSO..",
    ".OOOOOOOO.",
];
const KNIGHT_10: [&str; 10] = [
    "..........",
    "...OOOO...",
    "..OHOMSO..",
    ".OHMOHMSO.",
    ".OOOOHMSO.",
    "...OHMSSO.",
    "..OHMMSSO.",
    ".OHHMMSSO.",
    ".OSSSSSSO.",
    ".OOOOOOOO.",
];
const BISHOP_10: [&str; 10] = [
    "....OO....",
    "...OHHO...",
    "..OHHMSO..",
    ".OHHMOOSO.",
    ".OHMMOSSO.",
    "..OOHSSO..",
    "....OHSO..",
    "..OHHMMSSO",
    ".OHHHMMMSO",
    ".OOOOOOOO.",
];
const ROOK_10: [&str; 10] = [
    "..........",
    "..O.OO.O..",
    "..OHMMSO..",
    "..OSSSSO..",
    "..OHMSSO..",
    "..OHMSSO..",
    "..OHMSSO..",
    ".OHHMMSSO.",
    ".OSSSSSSO.",
    ".OOOOOOOO.",
];
const QUEEN_10: [&str; 10] = [
    "....OO....",
    ".OO.OHHO.O",
    ".OHOOHMOOH",
    "..OHHMMMSO",
    "..OOHMMSSO",
    "...OOHMSO.",
    "...OHMSSO.",
    "..OHHMMSSO",
    ".OHHHMMMSO",
    ".OOOOOOOO.",
];
const KING_10: [&str; 10] = [
    "....OO....",
    "...OOHHO..",
    "....OO....",
    ".OOOOHHOO.",
    ".OHMMMSSO.",
    "..OOHMSO..",
    "..OHMMSO..",
    ".OHHMMMSO.",
    ".OSSSSSSO.",
    ".OOOOOOOO.",
];

const PIECES_10: [&[&str; 10]; 6] = [
    &PAWN_10, &KNIGHT_10, &BISHOP_10, &ROOK_10, &QUEEN_10, &KING_10,
];

// Tier C — 8×8 pixels (8×4 tiles).
const PAWN_8: [&str; 8] = [
    "........", "........", "..OOOO..", "..OHSO..", "...OO...", ".OHMMSO.", ".OSSSSO.", ".OOOOOO.",
];
const KNIGHT_8: [&str; 8] = [
    "........", "..OOOO..", ".OHOMSO.", ".OOOHSO.", "..OHMSO.", ".OHMMSO.", ".OSSSSO.", ".OOOOOO.",
];
const BISHOP_8: [&str; 8] = [
    "...OO...", "..OHMO..", "..OMOO..", "..OHSO..", "..OHSO..", ".OHMMSO.", ".OSSSSO.", ".OOOOOO.",
];
const ROOK_8: [&str; 8] = [
    "........", ".O.OO.O.", ".OHMMSO.", ".OHMSSO.", ".OHMSSO.", ".OHMMSO.", ".OSSSSO.", ".OOOOOO.",
];
const QUEEN_8: [&str; 8] = [
    ".O.OO.O.", ".OOHMOO.", "..OHSO..", "..OHSO..", "..OHSO..", ".OHMMSO.", ".OSSSSO.", ".OOOOOO.",
];
const KING_8: [&str; 8] = [
    "...OO...", "..OHMO..", ".OOMMOO.", "..OHSO..", "..OHSO..", ".OHMMSO.", ".OSSSSO.", ".OOOOOO.",
];

const PIECES_8: [&[&str; 8]; 6] = [&PAWN_8, &KNIGHT_8, &BISHOP_8, &ROOK_8, &QUEEN_8, &KING_8];

// Tier D — 16×16 pixels (16×8 tiles) for maximized pure-text terminals.
const PIECES_16: [&[&str; 16]; 6] = [
    &PAWN_16, &KNIGHT_16, &BISHOP_16, &ROOK_16, &QUEEN_16, &KING_16,
];

fn sprite_rows(cell_w: u16, cell_h: u16, kind: usize) -> Option<(&'static [&'static str], usize)> {
    match (cell_w, cell_h) {
        (16, 8) => Some((PIECES_16[kind], 16)),
        (12, 6) => Some((PIECES_12[kind], 12)),
        (10, 5) => Some((PIECES_10[kind], 10)),
        (8, 4) => Some((PIECES_8[kind], 8)),
        _ => None,
    }
}

/// Map a piece kind to its sprite index.
fn kind_index(kind: PieceKind) -> usize {
    match kind {
        PieceKind::Pawn => 0,
        PieceKind::Knight => 1,
        PieceKind::Bishop => 2,
        PieceKind::Rook => 3,
        PieceKind::Queen => 4,
        PieceKind::King => 5,
    }
}

// ===== Unicode / ASCII fallback glyphs =====

/// Chess glyph for a piece (Unicode style).
pub fn piece_glyph(kind: PieceKind, color: ChessColor) -> char {
    match (kind, color) {
        (PieceKind::King, ChessColor::White) => '♔',
        (PieceKind::Queen, ChessColor::White) => '♕',
        (PieceKind::Rook, ChessColor::White) => '♖',
        (PieceKind::Bishop, ChessColor::White) => '♗',
        (PieceKind::Knight, ChessColor::White) => '♘',
        (PieceKind::Pawn, ChessColor::White) => '♙',
        (PieceKind::King, ChessColor::Black) => '♚',
        (PieceKind::Queen, ChessColor::Black) => '♛',
        (PieceKind::Rook, ChessColor::Black) => '♜',
        (PieceKind::Bishop, ChessColor::Black) => '♝',
        (PieceKind::Knight, ChessColor::Black) => '♞',
        (PieceKind::Pawn, ChessColor::Black) => '♟',
    }
}

/// ASCII letter for a piece (ASCII style).
fn ascii_letter(kind: PieceKind, color: ChessColor) -> char {
    let ch = match kind {
        PieceKind::King => 'K',
        PieceKind::Queen => 'Q',
        PieceKind::Rook => 'R',
        PieceKind::Bishop => 'B',
        PieceKind::Knight => 'N',
        PieceKind::Pawn => 'P',
    };
    match color {
        ChessColor::White => ch.to_ascii_uppercase(),
        ChessColor::Black => ch.to_ascii_lowercase(),
    }
}

fn body_color(color: ChessColor) -> RtColor {
    match color {
        ChessColor::White => RtColor::Rgb(0xFF, 0xFF, 0xFF),
        ChessColor::Black => RtColor::Rgb(0x11, 0x11, 0x11),
    }
}

/// Render a centred bold Unicode glyph on the middle row of `rect`.
pub fn render_unicode_glyph(buf: &mut Buffer, rect: Rect, piece: &Piece, square_bg: RtColor) {
    let ch = piece_glyph(piece.kind, piece.color);
    let color = if std::env::var("NO_COLOR").is_ok() {
        RtColor::Reset
    } else {
        body_color(piece.color)
    };
    render_char(buf, rect, rect.height / 2, ch.to_string(), color, square_bg);
}

/// Darken an RGB colour by roughly 22% for grounded shadows. Non-RGB colours
/// are returned unchanged.
fn darken22(bg: RtColor) -> RtColor {
    match bg {
        RtColor::Rgb(r, g, b) => RtColor::Rgb(
            (r as u16 * 78 / 100) as u8,
            (g as u16 * 78 / 100) as u8,
            (b as u16 * 78 / 100) as u8,
        ),
        other => other,
    }
}

/// Render the Unicode or ASCII fallback style for a piece inside `rect`.
/// Unicode: centred bold glyph on the middle row plus a 3-char grounded
/// shadow (`▀▀▀` in a 22%-darkened shade of `square_bg`) on the row below.
/// ASCII: centred bold letter (`K` / `k` …).
pub fn render_fallback_glyph(
    buf: &mut Buffer,
    rect: Rect,
    piece: &Piece,
    square_bg: RtColor,
    style: crate::config::PieceStyle,
) {
    match style {
        crate::config::PieceStyle::Ascii => {
            let ch = ascii_letter(piece.kind, piece.color);
            let symbol = format!("[{ch}]");
            let color = if std::env::var("NO_COLOR").is_ok() {
                RtColor::Reset
            } else {
                body_color(piece.color)
            };
            let glyph_w = symbol.chars().count() as u16;
            let px = rect.left() + rect.width.saturating_sub(glyph_w) / 2;
            let py = rect.top() + rect.height / 2;
            let mut cell = Cell::default();
            cell.set_symbol(&symbol);
            cell.set_style(
                Style::new()
                    .fg(color)
                    .bg(square_bg)
                    .add_modifier(Modifier::BOLD),
            );
            if let Some(cell_ref) = buf.cell_mut(Position::from((px, py))) {
                *cell_ref = cell;
            }
        }
        _ => {
            let ch = piece_glyph(piece.kind, piece.color);
            let color = if std::env::var("NO_COLOR").is_ok() {
                RtColor::Reset
            } else {
                body_color(piece.color)
            };
            render_char(buf, rect, rect.height / 2, ch.to_string(), color, square_bg);
            // Grounded 3-char shadow on the row directly below the piece.
            if rect.height >= 2 {
                let shadow_y = rect.top() + rect.height / 2 + 1;
                if shadow_y < rect.bottom() {
                    let shadow_x = rect.left().saturating_add(rect.width.saturating_sub(3) / 2);
                    let shadow_color = darken22(square_bg);
                    for dx in 0..3u16 {
                        let x = shadow_x.saturating_add(dx);
                        if x < rect.right() {
                            let mut cell = Cell::default();
                            cell.set_symbol("▀");
                            cell.set_style(Style::new().fg(shadow_color).bg(square_bg));
                            if let Some(cell_ref) = buf.cell_mut(Position::from((x, shadow_y))) {
                                *cell_ref = cell;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn render_char(
    buf: &mut Buffer,
    rect: Rect,
    row_within_cell: u16,
    symbol: String,
    fg: RtColor,
    bg: RtColor,
) {
    let glyph_w = symbol.chars().count() as u16;
    let px = rect.left() + rect.width.saturating_sub(glyph_w) / 2;
    let py = rect.top().saturating_add(row_within_cell);
    let style = Style::new().fg(fg).bg(bg).add_modifier(Modifier::BOLD);
    let mut cell = Cell::default();
    cell.set_symbol(&symbol);
    cell.set_style(style);
    let rect = Rect {
        x: px,
        y: py,
        width: glyph_w.max(1),
        height: 1,
    };
    for x in rect.left()..rect.right() {
        if let Some(cell_ref) = buf.cell_mut(Position::from((x, py))) {
            *cell_ref = cell.clone();
        }
    }
}

// ===== TrueColor half-block engine =====

/// Render a piece into a square rect using 4-tone outlined TrueColor
/// half-blocks. `rect` is the inner cell area.
///
/// Supported 1:1 mappings (sprite pixels → terminal cells, each cell covers
/// two pixel rows):
///   - 12×6 tiles: 12×12 sprite (6 cell rows × 12 cell cols)
///   - 10×5 tiles: 10×10 sprite (5 cell rows × 10 cell cols)
///   - 8×4 tiles:  8×8 sprite (4 cell rows × 8 cell cols)
///
/// Anything smaller falls back to the clean Unicode glyph style.
pub fn render_piece_to_square(
    buf: &mut Buffer,
    rect: Rect,
    piece: &Piece,
    square_bg: RtColor,
    theme: &UiPalette,
) {
    if !theme.supports_truecolor() {
        render_unicode_glyph(buf, rect, piece, square_bg);
        return;
    }

    let palette = palette_for(piece.color);
    let kind = kind_index(piece.kind);
    let (bitmap, _px_w) = match sprite_rows(rect.width, rect.height, kind) {
        Some(b) => b,
        None => {
            render_unicode_glyph(buf, rect, piece, square_bg);
            return;
        }
    };

    for cy in 0..rect.height as usize {
        let top_row = cy * 2;
        let bot_row = cy * 2 + 1;
        for cx in 0..rect.width as usize {
            let top_code = bitmap[top_row].as_bytes()[cx] as char;
            let bot_code = bitmap[bot_row].as_bytes()[cx] as char;
            let top_rgb = sprite_rgb(top_code, square_bg, palette);
            let bot_rgb = sprite_rgb(bot_code, square_bg, palette);

            let cell_x = rect.left() + cx as u16;
            let cell_y = rect.top() + cy as u16;
            let mut cell = Cell::default();
            if top_rgb == bot_rgb {
                cell.set_symbol(" ");
                cell.set_style(Style::new().bg(top_rgb));
            } else {
                cell.set_symbol("▀");
                cell.set_style(Style::new().fg(top_rgb).bg(bot_rgb));
            }
            if let Some(cell_ref) = buf.cell_mut(Position::from((cell_x, cell_y))) {
                *cell_ref = cell;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chess::board::Color as ChessColor;
    use crate::config::{ColorChoice, Config, PieceStyle, UrlSource};
    use crate::model::{Model, Screen};
    use crate::protocol::{MatchFound, ServerEvent, TimeControl, User};
    use crate::ui::board;
    use crate::ui::theme::UiPalette;
    use crate::update::update;
    use crate::view;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn base_config() -> Config {
        Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: "t".into(),
            url_source: UrlSource::Default,
            ascii: false,
            color: ColorChoice::Always,
            piece_style: PieceStyle::Pixel,
            version: "t".into(),
            manual_connect: false,
            offline: false,
            reduced_motion: false,
            engine: None,
        }
    }

    fn light_square_bg() -> RtColor {
        RtColor::Rgb(0xD2, 0xBC, 0x96)
    }

    fn all_pieces() -> Vec<Piece> {
        use crate::chess::board::PieceKind;
        let kinds = [
            PieceKind::Pawn,
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Rook,
            PieceKind::Queen,
            PieceKind::King,
        ];
        kinds
            .into_iter()
            .flat_map(|k| {
                [
                    Piece {
                        kind: k,
                        color: ChessColor::White,
                    },
                    Piece {
                        kind: k,
                        color: ChessColor::Black,
                    },
                ]
            })
            .collect()
    }

    fn white_pieces() -> Vec<Piece> {
        use crate::chess::board::PieceKind;
        [
            PieceKind::Pawn,
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Rook,
            PieceKind::Queen,
            PieceKind::King,
        ]
        .into_iter()
        .map(|k| Piece {
            kind: k,
            color: ChessColor::White,
        })
        .collect()
    }

    fn buf_text(buf: &Buffer) -> String {
        let mut out = String::new();
        let area = buf.area();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    fn signature(buf: &Buffer) -> String {
        let mut out = String::new();
        let area = buf.area();
        for y in 0..area.height {
            for x in 0..area.width {
                let cell = &buf[(x, y)];
                out.push_str(cell.symbol());
                out.push(':');
                out.push_str(&format!("{:?}", cell.fg));
                out.push(':');
                out.push_str(&format!("{:?}", cell.bg));
                out.push(';');
            }
        }
        out
    }

    fn check_tier<const N: usize>(label: &str, pieces: &[&[&str; N]], size: usize) {
        for bitmap in pieces.iter() {
            assert_eq!(bitmap.len(), size, "{label} sprite has wrong row count");
            for row in bitmap.iter() {
                assert_eq!(
                    row.len(),
                    size,
                    "{label} sprite row has wrong width: {row:?}"
                );
                assert!(
                    row.chars().all(|c| ".OHMS".contains(c)),
                    "{label} sprite contains invalid code in {row:?}"
                );
            }
        }
    }

    #[test]
    fn sprite_dimensions_and_palette_codes() {
        check_tier("12", &PIECES_12, 12);
        check_tier("10", &PIECES_10, 10);
        check_tier("8", &PIECES_8, 8);
        check_tier("16", &PIECES_16, 16);
    }

    #[test]
    fn rendered_pieces_are_pairwise_distinct() {
        let theme = UiPalette::color();
        let bg = light_square_bg();
        for (cell_w, cell_h) in [(12u16, 6u16), (10, 5), (8, 4)] {
            let mut sigs = Vec::new();
            for piece in white_pieces() {
                let mut buf = Buffer::empty(Rect {
                    x: 0,
                    y: 0,
                    width: cell_w,
                    height: cell_h,
                });
                render_piece_to_square(
                    &mut buf,
                    Rect {
                        x: 0,
                        y: 0,
                        width: cell_w,
                        height: cell_h,
                    },
                    &piece,
                    bg,
                    &theme,
                );
                sigs.push(signature(&buf));
            }
            for i in 0..sigs.len() {
                for j in (i + 1)..sigs.len() {
                    assert_ne!(
                        sigs[i], sigs[j],
                        "pieces {i} and {j} collide at {cell_w}×{cell_h}"
                    );
                }
            }
        }
    }

    #[test]
    fn rendered_16x16_pieces_distinct_and_4_tone() {
        let theme = UiPalette::color();
        let bg = light_square_bg();
        let mut sigs = Vec::new();
        for piece in white_pieces() {
            let mut buf = Buffer::empty(Rect {
                x: 0,
                y: 0,
                width: 16,
                height: 8,
            });
            render_piece_to_square(
                &mut buf,
                Rect {
                    x: 0,
                    y: 0,
                    width: 16,
                    height: 8,
                },
                &piece,
                bg,
                &theme,
            );
            let mut colours: Vec<RtColor> = Vec::new();
            let area = buf.area();
            for y in 0..area.height {
                for x in 0..area.width {
                    let cell = &buf[(x, y)];
                    let symbol = cell.symbol();
                    assert!(
                        symbol == " " || symbol == "▀",
                        "illegal symbol {symbol:?} in 16x16 {piece:?}"
                    );
                    assert_ne!(symbol, "▄");
                    for colour in [cell.fg, cell.bg] {
                        if colour != bg && !colours.contains(&colour) {
                            colours.push(colour);
                        }
                    }
                }
            }
            assert!(
                colours.len() >= 3,
                "16x16 piece {piece:?} renders fewer than 3 non-background colours: {colours:?}"
            );
            sigs.push(signature(&buf));
        }
        for i in 0..sigs.len() {
            for j in (i + 1)..sigs.len() {
                assert_ne!(sigs[i], sigs[j], "16x16 pieces {i} and {j} collide");
            }
        }
    }

    #[test]
    fn rendered_piece_uses_4_tones_and_half_blocks_only() {
        let theme = UiPalette::color();
        let bg = light_square_bg();
        for (cell_w, cell_h) in [(12u16, 6u16), (10, 5), (8, 4)] {
            for piece in white_pieces() {
                let mut buf = Buffer::empty(Rect {
                    x: 0,
                    y: 0,
                    width: cell_w,
                    height: cell_h,
                });
                render_piece_to_square(
                    &mut buf,
                    Rect {
                        x: 0,
                        y: 0,
                        width: cell_w,
                        height: cell_h,
                    },
                    &piece,
                    bg,
                    &theme,
                );
                let mut colours: Vec<RtColor> = Vec::new();
                let area = buf.area();
                for y in 0..area.height {
                    for x in 0..area.width {
                        let cell = &buf[(x, y)];
                        let symbol = cell.symbol();
                        assert!(
                            symbol == " " || symbol == "▀",
                            "illegal symbol {symbol:?} in {piece:?} at {cell_w}×{cell_h}"
                        );
                        assert_ne!(symbol, "▄");
                        for colour in [cell.fg, cell.bg] {
                            if colour != bg && !colours.contains(&colour) {
                                colours.push(colour);
                            }
                        }
                    }
                }
                assert!(
                    colours.len() >= 3,
                    "piece {piece:?} at {cell_w}×{cell_h} renders fewer than 3 non-background colours: {colours:?}"
                );
            }
        }
    }

    #[test]
    fn black_pieces_are_not_flat_blobs() {
        let theme = UiPalette::color();
        let bg = light_square_bg();
        for piece in all_pieces() {
            if piece.color != ChessColor::Black {
                continue;
            }
            let mut buf = Buffer::empty(Rect {
                x: 0,
                y: 0,
                width: 12,
                height: 6,
            });
            render_piece_to_square(
                &mut buf,
                Rect {
                    x: 0,
                    y: 0,
                    width: 12,
                    height: 6,
                },
                &piece,
                bg,
                &theme,
            );
            let mut colours: Vec<RtColor> = Vec::new();
            for y in 0..6 {
                for x in 0..12 {
                    let cell = &buf[(x, y)];
                    for colour in [cell.fg, cell.bg] {
                        if colour != bg && !colours.contains(&colour) {
                            colours.push(colour);
                        }
                    }
                }
            }
            assert!(
                colours.len() >= 3,
                "black piece {piece:?} is a flat blob: {colours:?}"
            );
        }
    }

    #[test]
    fn board_tile_scaling_thresholds() {
        let mut m = Model::new(base_config());
        update(&mut m, Msg::Connect);
        update(
            &mut m,
            Msg::ServerEvent(ServerEvent::MatchFound(MatchFound {
                match_id: "m1".into(),
                rated: true,
                color: "white".into(),
                you: User {
                    user_id: "u1".into(),
                    username: "sachin".into(),
                    rating: 1420,
                    games_played: 10,
                    wins: 5,
                    losses: 3,
                    draws: 2,
                    is_bot: false,
                    legend_id: String::new(),
                    style_tag: String::new(),
                },
                opponent: User {
                    user_id: "u2".into(),
                    username: "magnus".into(),
                    rating: 1495,
                    games_played: 12,
                    wins: 6,
                    losses: 4,
                    draws: 2,
                    is_bot: false,
                    legend_id: String::new(),
                    style_tag: String::new(),
                },
                time_control: TimeControl {
                    initial_ms: 600_000,
                    increment_ms: 0,
                },
                started_at: "t".into(),
            })),
        );
        assert_eq!(
            board::geometry(
                Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 50
                },
                &m
            )
            .cell_w,
            12
        );
        assert_eq!(
            board::geometry(
                Rect {
                    x: 0,
                    y: 0,
                    width: 84,
                    height: 42
                },
                &m
            )
            .cell_w,
            10
        );
        assert_eq!(
            board::geometry(
                Rect {
                    x: 0,
                    y: 0,
                    width: 68,
                    height: 34
                },
                &m
            )
            .cell_w,
            8
        );
        assert_eq!(
            board::geometry(
                Rect {
                    x: 0,
                    y: 0,
                    width: 52,
                    height: 26
                },
                &m
            )
            .cell_w,
            6
        );
        assert_eq!(
            board::geometry(
                Rect {
                    x: 0,
                    y: 0,
                    width: 40,
                    height: 20
                },
                &m
            )
            .cell_w,
            4
        );
    }

    fn offline_match_model() -> Model {
        let mut config = base_config();
        config.offline = true;
        let mut m = Model::new(config);
        m.screen = Screen::Match;
        m.board.local_bot_active = true;
        m.board.local_bot_legend = "carlsen".to_string();
        m.board.opponent_is_bot = true;
        m.board.opponent_name = "Magnus Carlsen".to_string();
        m.board.my_color = Some(ChessColor::White);
        m.board.side_to_move = ChessColor::White;
        m.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
        m
    }

    #[test]
    fn match_screen_98x48_renders_pixel_tiles_and_full_footer() {
        let m = offline_match_model();
        let mut buf = Buffer::empty(Rect {
            x: 0,
            y: 0,
            width: 98,
            height: 48,
        });
        view::render(
            &mut buf,
            Rect {
                x: 0,
                y: 0,
                width: 98,
                height: 48,
            },
            &m,
            &UiPalette::color(),
            0,
        );
        let text = buf_text(&buf);
        assert!(!text.contains('▄'), "inverted block glyph leaked: {text}");
        // At 98×48 the sidebar is 30 cols, so cells are 6 wide and pieces fall
        // back to clean Unicode glyphs (e.g. ♜) rather than half-blocks.
        assert!(text.contains('♜'), "pieces missing at 98×48: {text}");
        let footer = text.lines().last().unwrap_or("");
        let trimmed = footer.trim_end();
        assert!(
            trimmed.contains("offline"),
            "offline prefix missing: {trimmed:?}"
        );
        assert!(
            trimmed.contains("Space jump"),
            "jump hint missing: {trimmed:?}"
        );
        // Narrow sidebar (<104 cols) drops [f] Flip to avoid clipping.
        assert!(
            !trimmed.contains("f flip"),
            "narrow footer should drop f flip: {trimmed:?}"
        );
    }

    #[test]
    fn match_screen_140x52_renders_pixel_tiles_cleanly() {
        let m = offline_match_model();
        let mut buf = Buffer::empty(Rect {
            x: 0,
            y: 0,
            width: 140,
            height: 52,
        });
        view::render(
            &mut buf,
            Rect {
                x: 0,
                y: 0,
                width: 140,
                height: 52,
            },
            &m,
            &UiPalette::color(),
            0,
        );
        let text = buf_text(&buf);
        assert!(!text.contains('▄'), "inverted block glyph leaked: {text}");
        assert!(
            text.contains('▀'),
            "half-block pixel tiles missing at 140×52: {text}"
        );
        let footer = text.lines().last().unwrap_or("");
        assert!(
            footer.trim_end().contains("? manual"),
            "footer truncated at 140 cols: {:?}",
            footer.trim_end()
        );
        assert!(
            footer.trim_end().contains("f flip"),
            "wide footer should keep f flip: {:?}",
            footer.trim_end()
        );
    }

    #[test]
    fn board_title_has_no_piece_emoji() {
        let m = offline_match_model();
        let mut buf = Buffer::empty(Rect {
            x: 0,
            y: 0,
            width: 100,
            height: 40,
        });
        view::render(
            &mut buf,
            Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 40,
            },
            &m,
            &UiPalette::mono(),
            0,
        );
        let text = buf_text(&buf);
        assert!(text.contains("termchess"), "board title missing: {text}");
        assert!(
            text.contains("pixel · Tournament Green"),
            "skin title missing: {text}"
        );
    }

    #[test]
    fn refined_sprites_are_distinct_and_well_formed() {
        let valid = |row: &str| {
            row.chars()
                .all(|c| matches!(c, '.' | 'O' | 'H' | 'M' | 'S'))
        };
        let twelve: [&[&str; 12]; 4] = [&KING_12, &QUEEN_12, &BISHOP_12, &PAWN_12];
        let ten: [&[&str; 10]; 4] = [&KING_10, &QUEEN_10, &BISHOP_10, &PAWN_10];
        for sprites in twelve {
            assert_eq!(sprites.len(), 12, "12px sprite must have 12 rows");
            for row in sprites.iter() {
                assert_eq!(row.len(), 12, "12px sprite rows must be 12 wide");
                assert!(valid(row), "invalid palette char in 12px sprite: {row:?}");
            }
        }
        for sprites in ten {
            assert_eq!(sprites.len(), 10, "10px sprite must have 10 rows");
            for row in sprites.iter() {
                assert_eq!(row.len(), 10, "10px sprite rows must be 10 wide");
                assert!(valid(row), "invalid palette char in 10px sprite: {row:?}");
            }
        }
        let all: Vec<&[&str]> = twelve
            .iter()
            .map(|s| s.as_slice())
            .chain(ten.iter().map(|s| s.as_slice()))
            .collect();
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                assert_ne!(all[i], all[j], "sprites {i} and {j} must differ");
            }
        }
        assert!(
            KING_12[1].contains("OOHHOO"),
            "king cross bar missing: {:?}",
            KING_12[1]
        );
        let body_width = |sprites: &[&str]| {
            sprites
                .iter()
                .map(|r| r.chars().filter(|c| *c != '.').count())
                .max()
                .unwrap_or(0)
        };
        let nonempty_rows = |sprites: &[&str]| {
            sprites
                .iter()
                .filter(|r| r.chars().any(|c| c != '.'))
                .count()
        };
        assert!(
            nonempty_rows(&PAWN_12) < nonempty_rows(&KING_12),
            "pawn must be shorter than king"
        );
        assert!(
            body_width(&PAWN_12) < body_width(&KING_12),
            "pawn must be narrower than king"
        );
    }

    #[test]
    fn sidebar_is_never_crushed() {
        for (w, h) in [(150u16, 48), (120, 40), (98, 36)] {
            let mut m = offline_match_model();
            m.board.opponent_name = "Magnus Carlsen".to_string();
            let screen = Rect {
                x: 0,
                y: 0,
                width: w,
                height: h,
            };
            let mut buf = Buffer::empty(screen);
            view::render(&mut buf, screen, &m, &UiPalette::mono(), 0);
            let text = buf_text(&buf);
            let panel = view::board_panel_rect(screen, &m);
            let sidebar_w = w.saturating_sub(panel.width).saturating_sub(1);
            assert!(
                sidebar_w >= 24,
                "sidebar {sidebar_w} cols at {w}x{h} (panel {})",
                panel.width
            );
            assert!(
                text.contains("Magnus Carlsen"),
                "opponent missing at {w}x{h}: {text}"
            );
            assert!(
                text.contains("moves"),
                "moves card missing at {w}x{h}: {text}"
            );
        }
    }

    #[test]
    fn sidebar_width_leaves_board_room() {
        let mut m = offline_match_model();
        m.board.opponent_name = "Magnus Carlsen".to_string();
        let screen = Rect {
            x: 0,
            y: 0,
            width: 98,
            height: 48,
        };
        let mut buf = Buffer::empty(screen);
        view::render(&mut buf, screen, &m, &UiPalette::mono(), 0);
        let text = buf_text(&buf);
        let panel_normal = view::board_panel_rect(screen, &m);
        assert!(
            panel_normal.width < screen.width,
            "non-zen board should leave sidebar room: panel={} screen={}",
            panel_normal.width,
            screen.width
        );
        assert!(text.contains("Magnus Carlsen"), "opponent missing: {text}");
        assert!(text.contains("moves"), "moves card missing: {text}");
    }

    #[test]
    fn both_rank_gutters_count_down() {
        let m = offline_match_model();
        let screen = Rect {
            x: 0,
            y: 0,
            width: 120,
            height: 40,
        };
        let mut buf = Buffer::empty(screen);
        view::render(&mut buf, screen, &m, &UiPalette::mono(), 0);
        let panel = view::board_panel_rect(screen, &m);
        let g = board::geometry(panel, &m);
        let left_x = g.board_x.saturating_sub(3);
        let right_x = g.board_x.saturating_add(g.board_w).saturating_add(1);
        // Left gutter: 8..1 top to bottom; right gutter must mirror it, never
        // repeat `8`.
        let mut left_labels = String::new();
        let mut right_labels = String::new();
        for rank in 0..8u8 {
            let y = g.board_y + rank as u16 * g.cell_h + g.cell_h / 2;
            left_labels.push(buf[(left_x, y)].symbol().chars().next().unwrap_or(' '));
            right_labels.push(buf[(right_x + 1, y)].symbol().chars().next().unwrap_or(' '));
        }
        assert_eq!(left_labels, "87654321", "left gutter: {left_labels}");
        assert_eq!(right_labels, "87654321", "right gutter: {right_labels}");
    }

    #[test]
    fn top_border_intact_around_board_panel() {
        let m = offline_match_model();
        let screen = Rect {
            x: 0,
            y: 0,
            width: 120,
            height: 40,
        };
        let mut buf = Buffer::empty(screen);
        view::render(&mut buf, screen, &m, &UiPalette::mono(), 0);
        let panel = view::board_panel_rect(screen, &m);
        let top = panel.top();
        let has_corner_left = buf[(panel.left(), top)].symbol() == "╭";
        let has_corner_right = buf[(panel.right().saturating_sub(1), top)].symbol() == "╮";
        let has_horiz = (panel.left()..panel.right()).any(|x| buf[(x, top)].symbol() == "─");
        assert!(has_corner_left, "top-left corner missing");
        assert!(has_corner_right, "top-right corner missing");
        assert!(has_horiz, "top horizontal border missing");
    }

    /// Regression test: `PieceStyle::Hd` must still render pieces when no
    /// terminal graphics protocol is available (TestBackend). Previously the
    /// `Hd` arm in the half-block fallback did nothing, producing an empty
    /// board (squares with colour but no pieces).
    #[test]
    fn hd_style_renders_pieces_without_graphics_protocol() {
        let mut config = base_config();
        config.piece_style = PieceStyle::Hd;
        config.offline = true;
        let mut m = Model::new(config);
        m.screen = Screen::Match;
        m.board.local_bot_active = true;
        m.board.local_bot_legend = "carlsen".to_string();
        m.board.opponent_is_bot = true;
        m.board.opponent_name = "Magnus Carlsen".to_string();
        m.board.my_color = Some(ChessColor::White);
        m.board.side_to_move = ChessColor::White;
        m.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();

        let screen = Rect {
            x: 0,
            y: 0,
            width: 120,
            height: 40,
        };
        let mut buf = Buffer::empty(screen);
        view::render(&mut buf, screen, &m, &UiPalette::mono(), 0);
        let text = buf_text(&buf);

        // Board must not be empty: pieces must render via half-block fallback.
        assert!(
            text.contains('▀') || text.contains('♔') || text.contains('♚'),
            "pieces missing from board with Hd style and no graphics protocol:\n{text}"
        );
    }

    use crate::message::Msg;
}
