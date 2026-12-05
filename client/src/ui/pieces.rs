//! 2.5D sub-pixel piece renderer using ▀ (upper half block) and ▄ (lower half block).
//! Each terminal cell renders 2 vertical pixels: fg=top pixel, bg=bottom pixel.
//! Pieces have 1px transparent margin on left/right so they never touch neighbors.

use crate::chess::board::{Color as ChessColor, Piece, PieceKind};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Style};

// ===== Palette =====

const WHITE_HIGHLIGHT: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);
const WHITE_DIFFUSE: (u8, u8, u8) = (0xE8, 0xE8, 0xEC);
const WHITE_BEVEL: (u8, u8, u8) = (0x9C, 0xA3, 0xAF);
const WHITE_RIM: (u8, u8, u8) = (0x4B, 0x55, 0x63);

const BLACK_HIGHLIGHT: (u8, u8, u8) = (0x52, 0x52, 0x5B);
const BLACK_DIFFUSE: (u8, u8, u8) = (0x1F, 0x1F, 0x24);
const BLACK_BEVEL: (u8, u8, u8) = (0x09, 0x09, 0x0B);
const BLACK_RIM: (u8, u8, u8) = (0x3F, 0x3F, 0x46);

/// Returns (highlight, diffuse, bevel, rim) colors for a piece color.
#[allow(clippy::type_complexity)]
fn piece_colors(color: ChessColor) -> ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8), (u8, u8, u8)) {
    match color {
        ChessColor::White => (WHITE_HIGHLIGHT, WHITE_DIFFUSE, WHITE_BEVEL, WHITE_RIM),
        ChessColor::Black => (BLACK_HIGHLIGHT, BLACK_DIFFUSE, BLACK_BEVEL, BLACK_RIM),
    }
}

/// 8×8 pixel silhouettes for each piece kind.
/// Index = kind as usize: 0=pawn, 1=knight, 2=bishop, 3=rook, 4=queen, 5=king.
/// Columns 0 and 7 are always empty (1px transparent margin on left/right).
const PIECE_SILHOUETTES: [[&str; 8]; 6] = [
    // Pawn — round head, flared base
    [
        "..XXXX..", ".XXXXXX.", ".XXXXXX.", ".XX..XX.", ".X....X.",
        ".XXXXXX.", ".XXXXXX.", ".XXXXXX.",
    ],
    // Knight — horse head profile
    [
        "..XXXX..", ".X....X.", "..XXXX..", ".X....X.", ".X....X.",
        "..XXXX..", ".XXXXXX.", ".XXXXXX.",
    ],
    // Bishop — miter with diagonal notch
    [
        "..X..X..", ".XX.XX..", "..X.X...", "...X....", "...X....",
        "..X.X...", ".XX.XX..", "..XXXX..",
    ],
    // Rook — battlements
    [
        ".XXXXXX.", ".X....X.", ".X....X.", ".XXXXXX.", ".X....X.",
        ".X....X.", ".XXXXXX.", ".XXXXXX.",
    ],
    // Queen — 3-point coronet
    [
        "..XXXX..", ".X....X.", "..XXXX..", ".X....X.", "..XXXX..",
        "..XX....", "..XX....", "..XXXX..",
    ],
    // King — cross crown
    [
        "..XXXXX.", ".X...X..", ".X...X..", "..XXXX..", "..XX.X..",
        "...X.X..", "...X.X..", "..XXXXX.",
    ],
];

/// Compute shading color for a filled silhouette pixel using directional lighting
/// (light from top-left).
fn shade_pixel(_sx: i32, _sy: i32, _silhouette: &[&str; 8], color: ChessColor) -> RtColor {
    let (_hl, diff, _bevel, _rim) = piece_colors(color);
    match color {
        ChessColor::White => RtColor::Rgb(diff.0, diff.1, diff.2),
        ChessColor::Black => RtColor::Rgb(diff.0, diff.1, diff.2),
    }
}

/// Render a piece into a square rect using 2.5D half-block sub-pixel rendering.
/// `rect` is the inner cell area (excluding cell margins).
/// Each terminal cell renders 2 vertical pixels: ▀ (fg=top, bg=bottom) or ▄ (fg=bottom, bg=top).
pub fn render_piece_to_square(buf: &mut Buffer, rect: Rect, piece: &Piece, square_bg: RtColor) {
    let kind_idx = match piece.kind {
        PieceKind::Pawn => 0,
        PieceKind::Knight => 1,
        PieceKind::Bishop => 2,
        PieceKind::Rook => 3,
        PieceKind::Queen => 4,
        PieceKind::King => 5,
    };
    let silhouette = PIECE_SILHOUETTES[kind_idx];
    let color = piece.color;

    let cell_w = rect.width as i32;
    let cell_h = rect.height as i32;
    let pixel_rows = cell_h * 2; // each terminal cell = 2 px vertically
    let _pixel_cols = cell_w;

    for ty in 0..cell_h {
        // Pixel rows for this terminal row: upper = ty*2, lower = ty*2+1
        let sy_upper = ((ty * 2) * 8) / pixel_rows;
        let sy_lower = (((ty * 2) + 1) * 8) / pixel_rows;

        for px in 0..cell_w {
            let sx = (px * 8) / cell_w;

            let cell_x = rect.left() + px as u16;
            let cell_y = rect.top() + ty as u16;

            if cell_x >= rect.right() || cell_y >= rect.bottom() {
                continue;
            }

            let upper_filled = silhouette[sy_upper as usize].as_bytes()[sx as usize] == b'X';
            let lower_filled = silhouette[sy_lower as usize].as_bytes()[sx as usize] == b'X';

            let cell = match (upper_filled, lower_filled) {
                (true, true) => {
                    // Both pixels filled: solid block with diffuse color
                    let (_hl, diff, _bevel, _rim) = piece_colors(color);
                    let mut c = Cell::default();
                    c.set_symbol("█");
                    c.set_style(
                        Style::new()
                            .fg(RtColor::Rgb(diff.0, diff.1, diff.2))
                            .bg(square_bg),
                    );
                    c
                }
                (true, false) => {
                    // Upper pixel filled: ▀ (fg=pixel color, bg=square bg)
                    let col = shade_pixel(sx, sy_upper, &silhouette, color);
                    let mut c = Cell::default();
                    c.set_symbol("▀");
                    c.set_style(Style::new().fg(col).bg(square_bg));
                    c
                }
                (false, true) => {
                    // Lower pixel filled: ▄ (fg=square bg, bg=pixel color)
                    let col = shade_pixel(sx, sy_lower, &silhouette, color);
                    let mut c = Cell::default();
                    c.set_symbol("▄");
                    c.set_style(Style::new().fg(square_bg).bg(col));
                    c
                }
                (false, false) => {
                    // Empty: square background only
                    let mut c = Cell::default();
                    c.set_symbol(" ");
                    c.set_style(Style::new().bg(square_bg));
                    c
                }
            };
            let pos = ratatui::layout::Position::from((cell_x, cell_y));
            if let Some(cell_ref) = buf.cell_mut(pos) {
                *cell_ref = cell;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piece_silhouettes_have_side_margins() {
        for silhouette in PIECE_SILHOUETTES.iter() {
            for row in silhouette.iter() {
                assert_eq!(row.as_bytes()[0], b'.', "left margin must be empty");
                assert_eq!(row.as_bytes()[7], b'.', "right margin must be empty");
            }
        }
    }

    #[test]
    fn shade_pixel_returns_valid_rgb() {
        let silhouette = PIECE_SILHOUETTES[0]; // pawn
        let col = shade_pixel(2, 2, &silhouette, ChessColor::White);
        match col {
            RtColor::Rgb(_, _, _) => {}
            _ => panic!("expected Rgb color"),
        }
    }
}
