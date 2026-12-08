//! Crisp Quadrant-Block Staunton chess piece renderer using Unicode
//! Quadrant Blocks (U+2580–U+259F). Each terminal cell renders a 2×2
//! sub-pixel grid:
//!   bit 0 (1): top-left   (sx, sy)
//!   bit 1 (2): top-right  (sx+1, sy)
//!   bit 2 (4): bottom-left (sx, sy+1)
//!   bit 3 (8): bottom-right (sx+1, sy+1)
//!
//! Pieces are defined as crisp 16×8 Staunton silhouettes for 8×4 tiles
//! (16×8 sub-pixel canvas, 1:1 mapping) and 12×6 silhouettes for 6×3
//! tiles (12×6 sub-pixel canvas, 1:1 mapping). All bitmaps keep strict
//! padding: columns 0-1 and 14-15 (16×8) or 0-1 and 10-11 (12×6) and
//! rows 0 and last are always empty so pieces look elegantly framed
//! inside their square and never touch adjacent ranks or files:
//!   - 8×4 tiles: 16×8 bitmap maps 1:1 to quadrant blocks (8 cols × 4 rows)
//!   - 6×3 tiles: 12×6 bitmap maps 1:1 to quadrant blocks (6 cols × 3 rows)
//!   - 4×2 tiles: fall back to centered bold Unicode glyphs (handled in board.rs)
//!
//! Colors: pure #FFFFFF for White pieces, #111111 for Black pieces,
//! on square_bg. When `NO_COLOR` is set the foreground is Reset so the
//! terminal default is used (monochrome fallback).

use crate::chess::board::{Color as ChessColor, Piece, PieceKind};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Modifier, Style};

// ===== Palette =====

const WHITE_PIECE: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);
const BLACK_PIECE: (u8, u8, u8) = (0x11, 0x11, 0x11);

/// Returns the fill color for a piece color.
/// When `NO_COLOR` is set, returns `Reset` so the terminal's default
/// foreground is used (monochrome / terminal fallback).
fn piece_color(color: ChessColor) -> RtColor {
    if std::env::var("NO_COLOR").is_ok() {
        return RtColor::Reset;
    }
    match color {
        ChessColor::White => RtColor::Rgb(WHITE_PIECE.0, WHITE_PIECE.1, WHITE_PIECE.2),
        ChessColor::Black => RtColor::Rgb(BLACK_PIECE.0, BLACK_PIECE.1, BLACK_PIECE.2),
    }
}

/// 16-entry lookup table: 4-bit mask → Unicode Quadrant Block char.
/// Bits: 0=top-left, 1=top-right, 2=bottom-left, 3=bottom-right.
const QUADRANTS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

/// 16×8 pixel silhouettes for each piece kind (used on 8×4 tiles,
/// 1:1 mapping to quadrant blocks: 8 cols × 4 rows).
/// Index = kind as usize: 0=pawn, 1=knight, 2=bishop, 3=rook, 4=queen, 5=king.
/// Columns 0-1 and 14-15 and rows 0 and 7 are always empty for side/top/bottom
/// padding so pieces never touch adjacent tiles.
const PIECE_16X8: [[&str; 8]; 6] = [
    // Pawn — visibly shorter than major pieces, round head, tapered waist,
    // wide flared base.
    [
        "................",
        "......####......",
        ".....######.....",
        "......####......",
        "......####......",
        ".....######.....",
        "....########....",
        "...##########...",
    ],
    // Knight — horse head facing left: pointed ear, snout jutting left,
    // clean throat cutout, arched mane.
    [
        "................",
        ".....###........",
        "...########.....",
        "..##########....",
        "..###..#####....",
        ".....#######....",
        "...##########...",
        "..############..",
    ],
    // Bishop — pointed dome with top finial orb, diagonal notch cutout,
    // narrow collar, wide base.
    [
        "................",
        ".....######.....",
        "....####..##....",
        "....########....",
        "......####......",
        ".....######.....",
        "....########....",
        "..############..",
    ],
    // Rook — 3 crisp battlements with clear gaps, straight tower,
    // flared castle base.
    [
        "................",
        "...##########...",
        "....########....",
        ".....######.....",
        ".....######.....",
        "....########....",
        "...##########...",
        "..############..",
    ],
    // Queen — wide splayed 3-point royal coronet with crown orbs,
    // slender hourglass waist, wide base.
    [
        "................",
        "..##....##....##",
        "..###.####.###..",
        "...##########...",
        "....########....",
        ".....######.....",
        "....########....",
        "..############..",
    ],
    // King — clear + cross standing cleanly above wide royal crown,
    // tapered waist, wide base (tallest).
    [
        "................",
        ".....######.....",
        ".......##.......",
        "...##########...",
        "....########....",
        ".....######.....",
        "....########....",
        "..############..",
    ],
];

/// 12×6 pixel silhouettes for each piece kind (used on 6×3 tiles,
/// 1:1 mapping to quadrant blocks: 6 cols × 3 rows).
/// Index = kind as usize: 0=pawn, 1=knight, 2=bishop, 3=rook, 4=queen, 5=king.
/// Columns 0-1 and 10-11 and rows 0 and 5 are always empty for side/top/bottom
/// padding.
const PIECE_12X6: [[&str; 6]; 6] = [
    // Pawn — visibly shorter than major pieces.
    [
        "............",
        "....####....",
        ".....##.....",
        "....####....",
        "...######...",
        "..########..",
    ],
    // Knight — horse head with arched mane.
    [
        "............",
        "....###.....",
        "..#######...",
        "..###..###..",
        ".....#####..",
        "...#######..",
    ],
    // Bishop — pointed dome with diagonal notch cutout.
    [
        "............",
        ".....##.....",
        "...###.##...",
        "...######...",
        "....####....",
        "..########..",
    ],
    // Rook — 3-tooth battlements with clear gaps.
    [
        "............",
        "..##..##....",
        "..########..",
        "..########..",
        "..######....",
        "..########..",
    ],
    // Queen — 3-point coronet, graceful waist, wide base.
    [
        "............",
        "..##.##.##..",
        "...######...",
        "....####....",
        "...######...",
        "..########..",
    ],
    // King — + cross crown, collar, wide base (tallest).
    [
        "............",
        "..######....",
        "..######....",
        "..########..",
        "..######....",
        "............",
    ],
];

/// Map a 2×2 sub-pixel block to its quadrant block character.
/// Each terminal cell covers bitmap columns [2*cx, 2*cx+1] and rows
/// [2*cy, 2*cy+1].
fn quadrant_char(bitmap: &[&str], cx: usize, cy: usize) -> char {
    let mut mask: u8 = 0;
    let sx = cx * 2;
    let sy = cy * 2;

    // Top-left
    if bitmap[sy].as_bytes()[sx] == b'#' {
        mask |= 0x01;
    }
    // Top-right
    if bitmap[sy].as_bytes()[sx + 1] == b'#' {
        mask |= 0x02;
    }
    // Bottom-left
    if bitmap[sy + 1].as_bytes()[sx] == b'#' {
        mask |= 0x04;
    }
    // Bottom-right
    if bitmap[sy + 1].as_bytes()[sx + 1] == b'#' {
        mask |= 0x08;
    }

    QUADRANTS[mask as usize]
}

/// Render a piece into a square rect using Quadrant-Block pixel art.
/// `rect` is the inner cell area.
///   - 8×4 tiles: 16×8 bitmap maps 1:1 to quadrant blocks (8 cols × 4 rows)
///   - 6×3 tiles: 12×6 bitmap maps 1:1 to quadrant blocks (6 cols × 3 rows)
///   - 4×2 tiles: handled by board.rs with Unicode glyphs
pub fn render_piece_to_square(buf: &mut Buffer, rect: Rect, piece: &Piece, square_bg: RtColor) {
    let kind_idx = match piece.kind {
        PieceKind::Pawn => 0,
        PieceKind::Knight => 1,
        PieceKind::Bishop => 2,
        PieceKind::Rook => 3,
        PieceKind::Queen => 4,
        PieceKind::King => 5,
    };
    let color = piece_color(piece.color);

    let cell_w = rect.width as usize;
    let cell_h = rect.height as usize;

    if cell_w == 8 && cell_h == 4 {
        // 1:1 mapping: 16×8 bitmap → 8×4 quadrant cells
        let bitmap = PIECE_16X8[kind_idx];
        for cy in 0..4 {
            for cx in 0..8 {
                let ch = quadrant_char(&bitmap, cx, cy);
                let cell_x = rect.left() + cx as u16;
                let cell_y = rect.top() + cy as u16;
                let mut cell = Cell::default();
                cell.set_symbol(&ch.to_string());
                cell.set_style(
                    Style::new()
                        .fg(color)
                        .bg(square_bg)
                        .add_modifier(Modifier::BOLD),
                );
                if let Some(cell_ref) =
                    buf.cell_mut(ratatui::layout::Position::from((cell_x, cell_y)))
                {
                    *cell_ref = cell;
                }
            }
        }
    } else if cell_w == 6 && cell_h == 3 {
        // 1:1 mapping: 12×6 bitmap → 6×3 quadrant cells
        let bitmap = PIECE_12X6[kind_idx];
        for cy in 0..3 {
            for cx in 0..6 {
                let ch = quadrant_char(&bitmap, cx, cy);
                let cell_x = rect.left() + cx as u16;
                let cell_y = rect.top() + cy as u16;
                let mut cell = Cell::default();
                cell.set_symbol(&ch.to_string());
                cell.set_style(
                    Style::new()
                        .fg(color)
                        .bg(square_bg)
                        .add_modifier(Modifier::BOLD),
                );
                if let Some(cell_ref) =
                    buf.cell_mut(ratatui::layout::Position::from((cell_x, cell_y)))
                {
                    *cell_ref = cell;
                }
            }
        }
    }
    // 4×2 tiles: handled by board.rs with Unicode glyphs
}

#[cfg(test)]
mod tests {
    use super::*;



    #[test]
    fn quadrant_char_maps_correctly() {
        let empty = ["................"; 8];
        assert_eq!(quadrant_char(&empty, 0, 0), ' ');
        assert_eq!(quadrant_char(&empty, 7, 3), ' ');

        let mut s = ["................"; 8];
        s[0] = "#.................";
        assert_eq!(quadrant_char(&s, 0, 0), '▘');

        let mut s = ["................"; 8];
        s[0] = "##................";
        s[1] = "##................";
        assert_eq!(quadrant_char(&s, 0, 0), '█');
    }
}
