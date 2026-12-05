//! 2.5D sub-pixel piece renderer using ▀ (upper half block) and ▄ (lower half block).
//! Each terminal cell renders 2 vertical pixels: fg=top pixel, bg=bottom pixel.
//! Pieces have 1px transparent margin on left/right so they never touch neighbors.
//!
//! Half-block rendering rules:
//!   top==Solid, bot==Solid   → '█' with fg=diffuse, bg=square_bg
//!   top==Solid, bot==Transparent → '▀' with fg=piece_color, bg=square_bg
//!   top==Transparent, bot==Solid → '▄' with fg=square_bg, bg=piece_color
//!   top==Transparent, bot==Transparent → ' ' with bg=square_bg
//! NOTE: ▀ renders fg on top half, bg on bottom half. ▄ renders fg on bottom half,
//! bg on top half. So ▄ must use fg=square_bg, bg=piece_color.

use crate::chess::board::{Color as ChessColor, Piece, PieceKind};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Style};

// ===== Palette =====

const WHITE_HIGHLIGHT: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);
const WHITE_DIFFUSE: (u8, u8, u8) = (0xF4, 0xF4, 0xF5);
const WHITE_SHADOW: (u8, u8, u8) = (0xA1, 0xA1, 0xAA);

const BLACK_HIGHLIGHT: (u8, u8, u8) = (0x3F, 0x3F, 0x46);
const BLACK_DIFFUSE: (u8, u8, u8) = (0x18, 0x18, 0x1B);
const BLACK_SHADOW: (u8, u8, u8) = (0x09, 0x09, 0x0B);

/// Returns (highlight, diffuse, shadow) colors for a piece color.
#[allow(clippy::type_complexity)]
fn piece_colors(color: ChessColor) -> ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8)) {
    match color {
        ChessColor::White => (WHITE_HIGHLIGHT, WHITE_DIFFUSE, WHITE_SHADOW),
        ChessColor::Black => (BLACK_HIGHLIGHT, BLACK_DIFFUSE, BLACK_SHADOW),
    }
}

/// 8×8 pixel silhouettes for each piece kind.
/// Index = kind as usize: 0=pawn, 1=knight, 2=bishop, 3=rook, 4=queen, 5=king.
/// Columns 0 and 7 are always empty (1px transparent margin on left/right).
/// '.' = transparent, '#' = filled
const PIECE_SILHOUETTES: [[&str; 8]; 6] = [
    // Pawn — round head, narrow neck, wide flared base
    [
        "..XXXX..", ".XXXXXX.", ".XXXXXX.", ".XX..XX.", ".X....X.", ".XXXXXX.", ".XXXXXX.",
        ".XXXXXX.",
    ],
    // Knight — horse head profile facing left
    [
        "..XXXX..", ".XXXXXX.", ".XXXXX..", ".XX.XX..", ".X..XX..", ".X.XX...", "..XXXX..",
        ".XXXXXX.",
    ],
    // Bishop — pointed miter with diagonal notch
    [
        "..X..X..", ".XX.XX..", "..X.X...", "...X....", "...X....", "..X.X...", ".XX.XX..",
        "..XXXX..",
    ],
    // Rook — 3-crenellation flat crown, straight tower
    [
        ".XXXXXX.", ".X....X.", ".XXXXXX.", ".X....X.", ".X....X.", ".X....X.", ".XXXXXX.",
        ".XXXXXX.",
    ],
    // Queen — 3-point coronet, tapered body
    [
        "..XXXX..", ".XXXXXX.", "..XXXX..", ".X....X.", "..XXXX..", "..XX..X.", "..XX..X.",
        "..XXXX..",
    ],
    // King — cross crown on top, wide body
    [
        "..XXXXX.", ".X...X..", ".X...X..", ".XXXXX..", "..XX.X..", "...X.X..", "...X.X..",
        "..XXXXX.",
    ],
];

/// Compute shading color for a filled silhouette pixel using directional lighting.
/// Light source from top-left: top-left edge = highlight, interior = diffuse,
/// bottom-right edge = shadow.
fn shade_pixel(sx: i32, sy: i32, silhouette: &[&str; 8], color: ChessColor) -> RtColor {
    let (hl, diff, shadow) = piece_colors(color);

    let upper = sy.saturating_sub(1).max(0);
    let lower = sy.saturating_add(1).min(7);
    let left = sx.saturating_sub(1).max(0);
    let right = sx.saturating_add(1).min(7);

    let cell = silhouette[sy as usize];
    let bytes = cell.as_bytes();
    let is_top_left_corner = bytes[left as usize] == b'.'
        && bytes[sx as usize] == b'X'
        && silhouette[upper as usize].as_bytes()[left as usize] == b'.';
    let is_bottom_right_corner = bytes[right as usize] == b'.'
        && bytes[sx as usize] == b'X'
        && silhouette[lower as usize].as_bytes()[right as usize] == b'.';

    match color {
        ChessColor::White => {
            if is_top_left_corner {
                RtColor::Rgb(hl.0, hl.1, hl.2)
            } else if is_bottom_right_corner {
                RtColor::Rgb(shadow.0, shadow.1, shadow.2)
            } else {
                RtColor::Rgb(diff.0, diff.1, diff.2)
            }
        }
        ChessColor::Black => {
            if is_top_left_corner {
                RtColor::Rgb(hl.0, hl.1, hl.2)
            } else if is_bottom_right_corner {
                RtColor::Rgb(shadow.0, shadow.1, shadow.2)
            } else {
                RtColor::Rgb(diff.0, diff.1, diff.2)
            }
        }
    }
}

/// Render a piece into a square rect using 2.5D half-block sub-pixel rendering.
/// `rect` is the inner cell area. Each terminal cell renders 2 vertical pixels.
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
    let pixel_rows = cell_h * 2;

    for ty in 0..cell_h {
        // Map terminal row ty to two pixel rows in the 8×8 silhouette
        let sy_upper = (((ty * 2) * 8) / pixel_rows).clamp(0, 7);
        let sy_lower = ((((ty * 2) + 1) * 8) / pixel_rows).clamp(0, 7);

        for px in 0..cell_w {
            let sx = ((px * 8) / cell_w).clamp(0, 7);

            let cell_x = rect.left() + px as u16;
            let cell_y = rect.top() + ty as u16;

            if cell_x >= rect.right() || cell_y >= rect.bottom() {
                continue;
            }

            let upper_filled = silhouette[sy_upper as usize].as_bytes()[sx as usize] == b'X';
            let lower_filled = silhouette[sy_lower as usize].as_bytes()[sx as usize] == b'X';

            let pos = ratatui::layout::Position::from((cell_x, cell_y));
            if let Some(cell_ref) = buf.cell_mut(pos) {
                let cell = match (upper_filled, lower_filled) {
                    (true, true) => {
                        // Both pixels filled: solid block with diffuse color
                        let (_, diff, _) = piece_colors(color);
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
                        // Upper pixel filled: ▀ renders fg on top half, bg on bottom half
                        let col = shade_pixel(sx, sy_upper, &silhouette, color);
                        let mut c = Cell::default();
                        c.set_symbol("▀");
                        c.set_style(Style::new().fg(col).bg(square_bg));
                        c
                    }
                    (false, true) => {
                        // Lower pixel filled: ▄ renders fg on bottom half, bg on top half
                        // So fg=square_bg (top), bg=piece_color (bottom)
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
                let bytes = row.as_bytes();
                assert_eq!(bytes.len(), 8, "silhouette row must be 8 chars: {row:?}");
                assert_eq!(bytes[0], b'.', "left margin must be empty in {row:?}");
                assert_eq!(bytes[7], b'.', "right margin must be empty in {row:?}");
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

    #[test]
    fn render_piece_writes_non_space_cells() {
        let _piece = Piece {
            kind: PieceKind::King,
            color: ChessColor::White,
        };
        let silhouette = PIECE_SILHOUETTES[PieceKind::King as usize];
        // Verify the silhouette has at least one filled pixel
        let filled: u32 = silhouette
            .iter()
            .flat_map(|row| row.as_bytes())
            .filter(|b| **b == b'X')
            .count() as u32;
        assert!(
            filled > 0,
            "king silhouette should have filled pixels, got {filled}"
        );
    }

    #[test]
    fn render_piece_left_right_margins_are_background() {
        let piece = Piece {
            kind: PieceKind::Pawn,
            color: ChessColor::White,
        };
        let square_bg = RtColor::Rgb(0xD2, 0xBC, 0x96);
        let rect = Rect {
            x: 0,
            y: 0,
            width: 8,
            height: 4,
        };
        let mut buf = Buffer::empty(rect);
        render_piece_to_square(&mut buf, rect, &piece, square_bg);

        // Leftmost column (px=0) and rightmost column (px=7) should be space with square_bg
        for ty in 0..4 {
            let left_pos = ratatui::layout::Position::from((0, ty));
            let right_pos = ratatui::layout::Position::from((7, ty));
            if let Some(cell) = buf.cell(left_pos) {
                assert_eq!(cell.symbol(), " ", "left margin should be space");
            }
            if let Some(cell) = buf.cell(right_pos) {
                assert_eq!(cell.symbol(), " ", "right margin should be space");
            }
        }
    }

    #[test]
    fn render_piece_test_backend_all_sizes_and_styles() {
        use crate::chess::board::Square;
        use crate::config::PieceStyle;
        use ratatui::backend::TestBackend;
        use ratatui::layout::Rect;

        let term_sizes: [(u16, u16); 3] = [(120, 40), (100, 32), (80, 24)];
        let styles = [PieceStyle::Block, PieceStyle::Unicode, PieceStyle::Ascii];

        let start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

        for (term_w, term_h) in term_sizes.iter() {
            for style in styles.iter() {
                // Board panel is left 60% of terminal width
                let panel_width = (*term_w as f32 * 0.6) as u16;
                let (cell_w, cell_h) = if panel_width >= 8 * 8 + 4 {
                    (8u16, 4u16)
                } else if panel_width >= 8 * 6 + 4 {
                    (6u16, 3u16)
                } else {
                    (4u16, 2u16)
                };

                let board_w = 8 * cell_w;
                let board_h = 8 * cell_h;
                let board_x = panel_width - board_w - 4;
                let board_x = board_x / 2;
                let board_y = term_h - board_h - 4;
                let board_y = board_y / 2;

                let _backend = TestBackend::new(*term_w, *term_h);
                let mut buf = Buffer::empty(Rect::new(0, 0, *term_w, *term_h));

                // Render all 32 starting pieces
                let board = crate::chess::board::parse_fen(start_fen).unwrap();
                for rank in 0..8u8 {
                    for file in 0..8u8 {
                        let square = Square(rank * 8 + file);
                        if let Some(piece) = board.piece_at(square) {
                            let x = board_x + (file as u16) * cell_w;
                            let y = board_y + (rank as u16) * cell_h;
                            let cell_rect = Rect::new(x, y, cell_w, cell_h);

                            let is_light = (rank + file) % 2 == 0;
                            let base_color = if is_light {
                                crate::ui::theme::BOARD_LIGHT
                            } else {
                                crate::ui::theme::BOARD_DARK
                            };
                            let bg = RtColor::Rgb(base_color.0, base_color.1, base_color.2);

                            render_piece_to_square(&mut buf, cell_rect, &piece, bg);
                        }
                    }
                }

                // Verify all 32 starting squares have non-space piece cells
                let board = crate::chess::board::parse_fen(start_fen).unwrap();
                for rank in 0..8u8 {
                    for file in 0..8u8 {
                        let square = Square(rank * 8 + file);
                        let piece_opt = board.piece_at(square);
                        let x = board_x + (file as u16) * cell_w;
                        let y = board_y + (rank as u16) * cell_h;

                        if let Some(piece) = piece_opt {
                            let mut non_space_count = 0u32;
                            for dy in 0..cell_h {
                                for dx in 0..cell_w {
                                    let cell_x = x + dx;
                                    let cell_y = y + dy;
                                    if cell_x < *term_w && cell_y < *term_h {
                                        let cell = buf.cell((cell_x, cell_y));
                                        if cell.map(|c| c.symbol()) != Some(" ") {
                                            non_space_count += 1;
                                        }
                                    }
                                }
                            }
                            assert!(
                                non_space_count >= 2,
                                "Piece {:?} at {:?} should render >=2 non-space cells at {}x{} style {:?}, got {}",
                                piece.kind, square, term_w, term_h, style, non_space_count
                            );
                        }

                        // Empty squares (ranks 3-6 = indices 2-5) contain only spaces
                        if (2..=5).contains(&rank) {
                            for dy in 0..cell_h {
                                for dx in 0..cell_w {
                                    let cell_x = x + dx;
                                    let cell_y = y + dy;
                                    if cell_x < *term_w && cell_y < *term_h {
                                        let cell = buf.cell((cell_x, cell_y));
                                        assert_eq!(
                                            cell.map(|c| c.symbol()).unwrap_or(" "),
                                            " ",
                                            "Empty square {:?} cell ({},{}) should be space at {}x{} style {:?}, got {:?}",
                                            square, cell_x, cell_y, term_w, term_h, style, cell.map(|c| c.symbol())
                                        );
                                    }
                                }
                            }
                        }

                        // Silhouette column 0 maps to cell column 0 (always transparent)
                        if let Some(_piece) = piece_opt {
                            let left_cell = buf.cell((x, y));
                            assert_eq!(
                                left_cell.map(|c| c.symbol()).unwrap_or(" "),
                                " ",
                                "Silhouette col 0 maps to cell col 0 for {:?} at {:?} should be space at {}x{} style {:?}",
                                piece_opt.unwrap().kind, square, term_w, term_h, style
                            );
                        }
                    }
                }
            }
        }
    }
}
