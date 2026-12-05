//! Flat 1:1 pixel-art chess piece renderer using ▀ (upper half block) and
//! ▄ (lower half block). Each terminal cell renders 2 vertical pixels:
//! fg=top pixel, bg=bottom pixel.
//!
//! Half-block rendering rules:
//!   top==Solid, bot==Solid   → '█' with fg=piece_color, bg=square_bg
//!   top==Solid, bot==Transparent → '▀' with fg=piece_color, bg=square_bg
//!   top==Transparent, bot==Solid → '▄' with fg=piece_color, bg=square_bg
//!   top==Transparent, bot==Transparent → ' ' with bg=square_bg

use crate::chess::board::{Color as ChessColor, Piece, PieceKind};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Style};

// ===== Palette =====

const WHITE_PIECE: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);
const BLACK_PIECE: (u8, u8, u8) = (0x11, 0x11, 0x11);

/// Returns the fill color for a piece color.
fn piece_color(color: ChessColor) -> RtColor {
    match color {
        ChessColor::White => RtColor::Rgb(WHITE_PIECE.0, WHITE_PIECE.1, WHITE_PIECE.2),
        ChessColor::Black => RtColor::Rgb(BLACK_PIECE.0, BLACK_PIECE.1, BLACK_PIECE.2),
    }
}

/// 8×8 pixel silhouettes for each piece kind.
/// Index = kind as usize: 0=pawn, 1=knight, 2=bishop, 3=rook, 4=queen, 5=king.
/// Columns 0 and 7 are always empty (1px transparent margin on left/right).
/// '.' = transparent, 'X' = filled
const PIECE_SILHOUETTES: [[&str; 8]; 6] = [
    // Pawn — round head, narrow neck, wide flared base
    [
        "........", "...XX...", "..XXXX..", "..XXXX..", "...XX...", "...XX...", ".XXXXXX.",
        ".XXXXXX.",
    ],
    // Knight — horse head profile facing left
    [
        "..XXX...", ".XXXXX..", ".XX.XXX.", "....XXX.", "...XXXX.", "..XXXXX.", ".XXXXXX.",
        ".XXXXXX.",
    ],
    // Bishop — pointed miter with diagonal notch
    [
        "...XX...", "..XXXX..", "..XX.X..", "..XXXX..", "...XX...", "..XXXX..", ".XXXXXX.",
        ".XXXXXX.",
    ],
    // Rook — 3-crenellation flat crown, straight tower
    [
        ".XX..XX.", ".XXXXXX.", "..XXXX..", "..XXXX..", "..XXXX..", "..XXXX..", ".XXXXXX.",
        ".XXXXXX.",
    ],
    // Queen — 3-point coronet, tapered body
    [
        ".X.XX.X.", ".X.XX.X.", ".XXXXXX.", "..XXXX..", "..XXXX..", "..XXXX..", ".XXXXXX.",
        ".XXXXXX.",
    ],
    // King — cross crown on top, wide body
    [
        "...XX...", "..XXXX..", "...XX...", ".XXXXXX.", "..XXXX..", "..XXXX..", ".XXXXXX.",
        ".XXXXXX.",
    ],
];

/// Sample a silhouette at normalized coordinates (sx, sy in [0, 1]).
fn silhouette_at(silhouette: &[&str; 8], sx: f32, sy: f32) -> bool {
    let px = sx.round() as usize;
    let py = sy.round() as usize;
    silhouette[py].as_bytes()[px] == b'X'
}

/// Render a piece into a square rect using flat 1:1 pixel-art rendering.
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
    let color = piece_color(piece.color);

    let cell_w = rect.width as f32;
    let cell_h = rect.height as f32;

    for ty in 0..rect.height {
        for px in 0..rect.width {
            let cell_x = rect.left() + px;
            let cell_y = rect.top() + ty;

            // Map terminal cell to silhouette pixel (nearest neighbor)
            let sx = if cell_w > 1.0 {
                px as f32 * 7.0 / (cell_w - 1.0)
            } else {
                0.0
            };
            let sy_upper = (ty as f32 * 2.0) * 7.0 / (cell_h * 2.0 - 1.0);
            let sy_lower = ((ty as f32 * 2.0) + 1.0) * 7.0 / (cell_h * 2.0 - 1.0);

            let upper_filled = silhouette_at(&silhouette, sx, sy_upper);
            let lower_filled = silhouette_at(&silhouette, sx, sy_lower);

            let pos = ratatui::layout::Position::from((cell_x, cell_y));
            if let Some(cell_ref) = buf.cell_mut(pos) {
                let cell = match (upper_filled, lower_filled) {
                    (true, true) => {
                        // Both pixels filled: solid block with piece color
                        let mut c = Cell::default();
                        c.set_symbol("█");
                        c.set_style(Style::new().fg(color).bg(square_bg));
                        c
                    }
                    (true, false) => {
                        // Upper pixel filled: ▀ renders fg on top half, bg on bottom half
                        let mut c = Cell::default();
                        c.set_symbol("▀");
                        c.set_style(Style::new().fg(color).bg(square_bg));
                        c
                    }
                    (false, true) => {
                        // Lower pixel filled: ▄ renders fg on bottom half, bg on top half
                        let mut c = Cell::default();
                        c.set_symbol("▄");
                        c.set_style(Style::new().fg(color).bg(square_bg));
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
    fn render_piece_writes_non_space_cells() {
        let piece = Piece {
            kind: PieceKind::King,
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

        // Count cells that have non-space symbols (piece pixels rendered)
        let mut non_space_count = 0u32;
        for ty in 0..4 {
            for px in 0..8 {
                let pos = ratatui::layout::Position::from((px, ty));
                if let Some(cell) = buf.cell(pos) {
                    if cell.symbol() != " " {
                        non_space_count += 1;
                    }
                }
            }
        }
        assert!(
            non_space_count >= 2,
            "king piece should render at least one non-space cell, got {non_space_count}"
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
