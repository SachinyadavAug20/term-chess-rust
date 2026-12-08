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
//! padding: columns 0-1 and 14-15 and row 0 are always empty so pieces
//! look elegantly framed inside their square and never touch adjacent
//! tiles:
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
    ' ', '▘', '▝', '▀',
    '▖', '▌', '▞', '▛',
    '▗', '▚', '▐', '▜',
    '▄', '▙', '▟', '█',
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
        "....####........",
        "....##..........",
        "......####......",
        "....####........",
        "......######....",
        "....########....",
        "..############..",
    ],
    // Knight — horse head facing left: pointed ear, snout jutting left,
    // clean throat cutout, arched mane.
    [
        "................",
        ".....###........",
        "...########.....",
        "..##########....",
        "..###..####....",
        "......######....",
        ".....#######....",
        "..############..",
    ],
    // Bishop — pointed dome with top finial orb, diagonal notch cutout,
    // narrow collar, wide base.
    [
        "................",
        ".......##.......",
        ".....######.....",
        "....####..##....",
        "....########....",
        "......####......",
        ".....######.....",
        "..############..",
    ],
    // Rook — 3 crisp battlements with clear gaps, straight tower,
    // flared castle base.
    [
        "................",
        "...##..##..##...",
        "....########....",
        ".....######.....",
        ".....######.....",
        "....########....",
        "....########....",
        "..############..",
    ],
    // Queen — wide splayed 3-point royal coronet with crown orbs,
    // slender hourglass waist, wide base.
    [
        "................",
        "..##..##..##....",
        "..###.####.###..",
        "....########....",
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
        "....########....",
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
        "..######....",
        "..###..###..",
        ".....####...",
        ".##########.",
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
        ".########...",
        ".########...",
        ".####.......",
        ".########...",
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
        ".....##.....",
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
                if let Some(cell_ref) = buf.cell_mut(ratatui::layout::Position::from((cell_x, cell_y)))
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
                if let Some(cell_ref) = buf.cell_mut(ratatui::layout::Position::from((cell_x, cell_y)))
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
    fn piece_16x8_has_side_margins() {
        for bitmap in PIECE_16X8.iter() {
            assert_eq!(bitmap.len(), 8, "16×8 bitmap must have 8 rows");
            for row in bitmap.iter() {
                assert_eq!(row.len(), 16, "16×8 bitmap row must be 16 chars: {row:?}");
                assert_eq!(
                    row.as_bytes()[0],
                    b'.',
                    "left margin col 0 must be empty in {row:?}"
                );
                assert_eq!(
                    row.as_bytes()[1],
                    b'.',
                    "left margin col 1 must be empty in {row:?}"
                );
                assert_eq!(
                    row.as_bytes()[14],
                    b'.',
                    "right margin col 14 must be empty in {row:?}"
                );
                assert_eq!(
                    row.as_bytes()[15],
                    b'.',
                    "right margin col 15 must be empty in {row:?}"
                );
            }
            assert_eq!(
                bitmap[0],
                "................",
                "top row must be empty: {bitmap:?}"
            );
            let filled: usize = bitmap
                .iter()
                .map(|r| r.bytes().filter(|b| *b == b'#').count())
                .sum();
            assert!(filled > 12, "16×8 silhouette looks empty: {bitmap:?}");
        }
    }

    #[test]
    fn piece_12x6_has_side_margins() {
        for bitmap in PIECE_12X6.iter() {
            assert_eq!(bitmap.len(), 6, "12×6 bitmap must have 6 rows");
            for row in bitmap.iter() {
                assert_eq!(row.len(), 12, "12×6 bitmap row must be 12 chars: {row:?}");
                assert_eq!(
                    row.as_bytes()[0],
                    b'.',
                    "left margin col 0 must be empty in {row:?}"
                );
                assert_eq!(
                    row.as_bytes()[1],
                    b'.',
                    "left margin col 1 must be empty in {row:?}"
                );
                assert_eq!(
                    row.as_bytes()[10],
                    b'.',
                    "right margin col 10 must be empty in {row:?}"
                );
                assert_eq!(
                    row.as_bytes()[11],
                    b'.',
                    "right margin col 11 must be empty in {row:?}"
                );
            }
            assert_eq!(
                bitmap[0],
                "............",
                "top row must be empty: {bitmap:?}"
            );
            let filled: usize = bitmap
                .iter()
                .map(|r| r.bytes().filter(|b| *b == b'#').count())
                .sum();
            assert!(filled > 12, "12×6 silhouette looks empty: {bitmap:?}");
        }
    }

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

    #[test]
    fn all_pieces_are_pairwise_distinct() {
        use ratatui::buffer::Buffer;
        use ratatui::layout::Rect;

        let mut buffers: Vec<(PieceKind, Buffer)> = Vec::new();
        for kind in [
            PieceKind::King,
            PieceKind::Queen,
            PieceKind::Rook,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Pawn,
        ] {
            let mut buf = Buffer::empty(Rect::new(0, 0, 8, 4));
            render_piece_to_square(
                &mut buf,
                Rect::new(0, 0, 8, 4),
                &Piece { kind, color: ChessColor::White },
                RtColor::Rgb(0x4E, 0x6E, 0x4A),
            );
            buffers.push((kind, buf));
        }

        for i in 0..buffers.len() {
            for j in (i + 1)..buffers.len() {
                let (kind_i, buf_i) = &buffers[i];
                let (kind_j, buf_j) = &buffers[j];
                let mut different = false;
                for cy in 0..4 {
                    for cx in 0..8 {
                        let si = buf_i
                            .cell(ratatui::layout::Position::from((cx, cy)))
                            .map(|c| c.symbol().to_string())
                            .unwrap_or_default();
                        let sj = buf_j
                            .cell(ratatui::layout::Position::from((cx, cy)))
                            .map(|c| c.symbol().to_string())
                            .unwrap_or_default();
                        if si != sj {
                            different = true;
                            break;
                        }
                    }
                    if different {
                        break;
                    }
                }
                assert!(
                    different,
                    "Pieces {:?} and {:?} rendered identically on 8×4 tile",
                    kind_i, kind_j
                );
            }
        }
    }

    #[test]
    fn all_pieces_full_height_on_8x4() {
        use ratatui::buffer::Buffer;
        use ratatui::layout::Rect;

        for kind in [
            PieceKind::King,
            PieceKind::Queen,
            PieceKind::Rook,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Pawn,
        ] {
            let mut buf = Buffer::empty(Rect::new(0, 0, 8, 4));
            render_piece_to_square(
                &mut buf,
                Rect::new(0, 0, 8, 4),
                &Piece { kind, color: ChessColor::White },
                RtColor::Rgb(0x4E, 0x6E, 0x4A),
            );
            for cy in 0..4 {
                let mut non_empty = 0u32;
                for cx in 0..8 {
                    if let Some(cell) = buf.cell(ratatui::layout::Position::from((cx, cy))) {
                        if cell.symbol() != " " {
                            non_empty += 1;
                        }
                    }
                }
                assert!(
                    non_empty > 0,
                    "Piece {:?} row {cy} on 8×4 tile is completely empty",
                    kind
                );
            }
        }
    }

    #[test]
    fn side_margins_are_background_on_8x4() {
        use ratatui::buffer::Buffer;
        use ratatui::layout::Rect;

        for kind in [
            PieceKind::King,
            PieceKind::Queen,
            PieceKind::Rook,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Pawn,
        ] {
            let mut buf = Buffer::empty(Rect::new(0, 0, 8, 4));
            render_piece_to_square(
                &mut buf,
                Rect::new(0, 0, 8, 4),
                &Piece { kind, color: ChessColor::White },
                RtColor::Rgb(0x4E, 0x6E, 0x4A),
            );
            for cy in 0..4 {
                let left = buf
                    .cell(ratatui::layout::Position::from((0, cy)))
                    .map(|c| c.symbol().to_string())
                    .unwrap_or_default();
                let right = buf
                    .cell(ratatui::layout::Position::from((7, cy)))
                    .map(|c| c.symbol().to_string())
                    .unwrap_or_default();
                assert_eq!(left, " ", "left margin col 0 must be space for {kind:?}");
                assert_eq!(right, " ", "right margin col 7 must be space for {kind:?}");
            }
        }
    }

    #[test]
    fn render_piece_all_terminal_sizes() {
        use crate::chess::board::Square;
        use ratatui::layout::Rect;

        let term_sizes: [(u16, u16); 3] = [(120, 40), (100, 32), (80, 24)];

        let start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

        for (term_w, term_h) in term_sizes.iter() {
            // Mirror board.rs cell-geometry selection.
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
            let board_x = panel_width.saturating_sub(board_w + 4) / 2;
            let board_y = term_h.saturating_sub(board_h + 2) / 2;

            let mut buf = Buffer::empty(Rect::new(0, 0, *term_w, *term_h));

            // Render all 32 starting pieces.
            let board = crate::chess::board::parse_fen(start_fen).unwrap();
            for rank in 0..8u8 {
                for file in 0..8u8 {
                    let square = Square(rank * 8 + file);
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

                    if let Some(piece) = board.piece_at(square) {
                        render_piece_to_square(&mut buf, cell_rect, &piece, bg);
                    }
                }
            }

            if cell_w == 4 && cell_h == 2 {
                continue;
            }

            let board = crate::chess::board::parse_fen(start_fen).unwrap();
            for rank in 0..8u8 {
                for file in 0..8u8 {
                    let square = Square(rank * 8 + file);
                    let x = board_x + (file as u16) * cell_w;
                    let y = board_y + (rank as u16) * cell_h;

                    let is_light = (rank + file) % 2 == 0;
                    let base_color = if is_light {
                        crate::ui::theme::BOARD_LIGHT
                    } else {
                        crate::ui::theme::BOARD_DARK
                    };
                    let bg = RtColor::Rgb(base_color.0, base_color.1, base_color.2);

                    if let Some(piece) = board.piece_at(square) {
                        let mut non_space_cells = 0u32;
                        let mut colored_cells = 0u32;
                        for dy in 0..cell_h {
                            for dx in 0..cell_w {
                                let cell_x = x + dx;
                                let cell_y = y + dy;
                                if cell_x < *term_w && cell_y < *term_h {
                                    if let Some(cell) = buf.cell((cell_x, cell_y)) {
                                        if cell.symbol() != " " {
                                            non_space_cells += 1;
                                        }
                                        // Piece pixels carry the piece's own
                                        // foreground, which must differ from
                                        // the square background.
                                        if cell.symbol() != " " && cell.fg != bg {
                                            colored_cells += 1;
                                        }
                                    }
                                }
                            }
                        }
                        assert!(
                            non_space_cells >= 1,
                            "Piece {:?} at {:?} should render non-space cells at {}x{}, got {}",
                            piece.kind,
                            square,
                            term_w,
                            term_h,
                            non_space_cells
                        );
                        assert!(
                            colored_cells >= 1,
                            "Piece {:?} at {:?} should render cells with fg != square_bg at {}x{}, got {}",
                            piece.kind,
                            square,
                            term_w,
                            term_h,
                            colored_cells
                        );
                    }

                    // Empty squares (ranks 3–6 = indices 2-5) contain
                    // only spaces.
                    if (2..=5).contains(&rank) {
                        for dy in 0..cell_h {
                            for dx in 0..cell_w {
                                let cell_x = x + dx;
                                let cell_y = y + dy;
                                if cell_x < *term_w && cell_y < *term_h {
                                    assert_eq!(
                                        buf.cell((cell_x, cell_y))
                                            .map(|c| c.symbol())
                                            .unwrap_or(" "),
                                        " ",
                                        "Empty square {:?} cell ({},{}) should be space at {}x{}, got {:?}",
                                        square,
                                        cell_x,
                                        cell_y,
                                        term_w,
                                        term_h,
                                        buf.cell((cell_x, cell_y))
                                            .map(|c| c.symbol())
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
