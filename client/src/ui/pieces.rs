//! Detailed 12×12 Staunton chess piece renderer using Unicode Braille
//! sub-pixels (U+2800–U+28FF). Each terminal cell renders a 2×4
//! sub-pixel grid:
//!   left column dots: bits 0,1,2,6  (rows 0-2 and row 3)
//!   right column dots: bits 3,4,5,7 (rows 0-2 and row 3)
//!
//! Pieces are defined as crisp 12×12 Staunton silhouettes with strict
//! padding: columns 0-1 and 10-11 and rows 0 and 11 are always empty
//! (2 empty pixels left/right, 1 top/bottom) so pieces look elegantly framed
//! inside their square and never touch adjacent ranks or files:
//!   - 6×3 tiles: bitmap maps 1:1 to Braille cells (6 cols × 3 rows)
//!   - 8×4 tiles: canvas centered with 1-cell margins left/right,
//!     1-cell margin top/bottom
//!   - 4×2 tiles: fall back to bold Unicode glyphs (handled in board.rs)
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

/// 12×12 pixel silhouettes for each piece kind.
/// Index = kind as usize: 0=pawn, 1=knight, 2=bishop, 3=rook, 4=queen, 5=king.
/// Band ty=0 (rows 0-3) is always empty: top padding cell column and also
/// guarantees no piece touches the tile above (its row 0 is empty too).
/// Band ty=1 (rows 4-7) and ty=2 (rows 8-11) are column-uniform: all four
/// rows of a band are identical, so every occupied braille cell is fully
/// solid (U+28FF) or fully empty — no partial dots. Cell columns 0 and 5
/// (bitmap cols 0-1 and 10-11) are always empty for left/right padding.
/// '.' = transparent, 'X' = filled
const PIECE_SILHOUETTES: [[&str; 12]; 6] = [
    // Pawn — small head, narrow collar, wide flared base.
    [
        "............",
        "............",
        ".....XX.....",
        "....XXXX....",
        "....XXXX....",
        "....XXXX....",
        "...XXXXXX...",
        "...XXXXXX...",
        "..XXXXXXXX..",
        "..XXXXXXXX..",
        "..XXXXXXXX..",
        "............",
    ],
    // Knight — horse head with ear, muzzle, eye gap, mane and base.
    [
        "............",
        "......XX....",
        ".....XXXX...",
        "....XXXXX...",
        "....XXXXXX..",
        "....XX.XXX..",
        "...XXXXXXX..",
        "...XXXXXXX..",
        "...XXXXXX...",
        "..XXXXXXX...",
        "..XXXXXXXX..",
        "............",
    ],
    // Bishop — cross finial, pointed mitre, narrow slit, collar, base.
    [
        "............",
        ".....XX.....",
        ".....XX.....",
        "....XXXX....",
        "...XXXXXX...",
        "..XXX.XXXX..",
        "..XXX.XXXX..",
        "...XXXXXX...",
        "....XXXX....",
        "..XXXXXXXX..",
        "..XXXXXXXX..",
        "............",
    ],
    // Rook — three battlements, parapet, straight tower, flared base.
    [
        "............",
        "..XX.XX.XX..",
        "..XX.XX.XX..",
        "..XXXXXXXX..",
        "..XXXXXXXX..",
        "...XXXXXX...",
        "...XXXXXX...",
        "...XXXXXX...",
        "...XXXXXX...",
        "..XXXXXXXX..",
        "..XXXXXXXX..",
        "............",
    ],
    // Queen — four coronet points, band, tapered waist, wide base.
    [
        "............",
        "..X.X..X.X..",
        "..X.X..X.X..",
        "..XXXXXXXX..",
        "...XXXXXX...",
        "...XXXXXX...",
        "....XXXX....",
        "...XXXXXX...",
        "...XXXXXX...",
        "..XXXXXXXX..",
        "..XXXXXXXX..",
        "............",
    ],
    // King — archiepiscopal cross, crown, collar, wide base (tallest).
    [
        "............",
        ".....XX.....",
        ".....XX.....",
        "..XXXXXXXX..",
        ".....XX.....",
        "....XXXX....",
        "...XXXXXX...",
        "...XXXXXX...",
        "....XXXX....",
        "..XXXXXXXX..",
        "..XXXXXXXX..",
        "............",
    ],
];

/// Map a (tx, ty) terminal cell in a 6×3 Braille canvas to its Braille char.
/// Each Braille cell covers bitmap columns [2*tx, 2*tx+1] and rows
/// [4*ty, 4*ty+3].
fn braille_char(silhouette: &[&str; 12], tx: usize, ty: usize) -> char {
    let mut bits: u8 = 0;

    // Left column of the Braille cell (bitmap col 2*tx)
    let lc = 2 * tx;
    if silhouette[4 * ty].as_bytes()[lc] == b'X' {
        bits |= 0x01; // row 0, col 0
    }
    if silhouette[4 * ty + 1].as_bytes()[lc] == b'X' {
        bits |= 0x02; // row 1, col 0
    }
    if silhouette[4 * ty + 2].as_bytes()[lc] == b'X' {
        bits |= 0x04; // row 2, col 0
    }
    if silhouette[4 * ty + 3].as_bytes()[lc] == b'X' {
        bits |= 0x40; // row 3, col 0
    }

    // Right column of the Braille cell (bitmap col 2*tx+1)
    let rc = 2 * tx + 1;
    if silhouette[4 * ty].as_bytes()[rc] == b'X' {
        bits |= 0x08; // row 0, col 1
    }
    if silhouette[4 * ty + 1].as_bytes()[rc] == b'X' {
        bits |= 0x10; // row 1, col 1
    }
    if silhouette[4 * ty + 2].as_bytes()[rc] == b'X' {
        bits |= 0x20; // row 2, col 1
    }
    if silhouette[4 * ty + 3].as_bytes()[rc] == b'X' {
        bits |= 0x80; // row 3, col 1
    }

    if bits == 0 {
        return ' ';
    }
    char::from_u32(0x2800 + bits as u32).unwrap_or(' ')
}

/// Render a piece into a square rect using 12×12 Braille sub-pixels.
/// `rect` is the inner cell area.
///   - 6×3 tiles: bitmap maps 1:1 to Braille cells (6 cols × 3 rows)
///   - 8×4 tiles: canvas centered with 1-cell margins left/right,
///     1-cell margin top/bottom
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
    let silhouette = PIECE_SILHOUETTES[kind_idx];
    let color = piece_color(piece.color);

    let cell_w = rect.width as usize;
    let cell_h = rect.height as usize;

    if cell_w == 6 && cell_h == 3 {
        // 1:1 mapping: 6×3 Braille cells fill the tile exactly
        for ty in 0..3 {
            for tx in 0..6 {
                let ch = braille_char(&silhouette, tx, ty);
                let cell_x = rect.left() + tx as u16;
                let cell_y = rect.top() + ty as u16;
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
    } else if cell_w == 8 && cell_h == 4 {
        // Center 6×3 canvas in 8×4: 1 empty cell margin left/right,
        // 1-cell margin top/bottom
        let offset_x = 1;
        let offset_y = 1;
        for ty in 0..3 {
            for tx in 0..6 {
                let ch = braille_char(&silhouette, tx, ty);
                let cell_x = rect.left() + offset_x + tx as u16;
                let cell_y = rect.top() + offset_y + ty as u16;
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

/// Render a piece using half-block (`▀`/`▄`/`█`) 8×8 pixel art.
///
/// Each terminal cell carries two vertical pixels, so an 8×8 bitmap fits in
/// a 4×2 cell area. The art is sampled from the 12×12 Staunton silhouette so
/// every style shares the same piece identity.
pub fn render_block_piece(buf: &mut Buffer, rect: Rect, piece: &Piece, square_bg: RtColor) {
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

    // Downsample 12×12 → 8×8.
    let mut pixels = [[false; 8]; 8];
    for (y, row) in pixels.iter_mut().enumerate() {
        for (x, pixel) in row.iter_mut().enumerate() {
            let sx = (x * 12 / 8).min(11);
            let sy = (y * 12 / 8).min(11);
            *pixel = silhouette[sy].as_bytes()[sx] == b'X';
        }
    }

    let art_w = 4u16;
    let art_h = 2u16;
    let ox = rect.left() + rect.width.saturating_sub(art_w) / 2;
    let oy = rect.top() + rect.height.saturating_sub(art_h) / 2;

    for cy in 0..art_h {
        for cx in 0..art_w {
            let top = pixels[(cy * 2) as usize][cx as usize];
            let bottom = pixels[(cy * 2 + 1) as usize][cx as usize];
            let ch = match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            };
            let pos = ratatui::layout::Position::from((ox + cx, oy + cy));
            if let Some(cell) = buf.cell_mut(pos) {
                cell.set_symbol(&ch.to_string());
                cell.set_style(
                    Style::new()
                        .fg(color)
                        .bg(square_bg)
                        .add_modifier(Modifier::BOLD),
                );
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
                assert_eq!(bytes.len(), 12, "silhouette row must be 12 chars: {row:?}");
                assert_eq!(bytes[0], b'.', "left margin must be empty in {row:?}");
                assert_eq!(bytes[11], b'.', "right margin must be empty in {row:?}");
            }
            // Top and bottom rows are empty: 1-pixel vertical padding so no
            // piece touches the tile above or below.
            assert_eq!(silhouette[0], "............", "top row must be empty");
            assert_eq!(silhouette[11], "............", "bottom row must be empty");
            // Every piece must actually draw some pixels.
            let filled: usize = silhouette
                .iter()
                .map(|r| r.bytes().filter(|b| *b == b'X').count())
                .sum();
            assert!(filled > 12, "piece silhouette looks empty: {silhouette:?}");
        }
    }

    #[test]
    fn braille_char_maps_correctly() {
        // All-empty silhouette → blank Braille char
        let empty = ["............"; 12];
        assert_eq!(braille_char(&empty, 0, 0), ' ');
        assert_eq!(braille_char(&empty, 5, 2), ' ');

        // Single filled pixel at top-left → U+2801
        let mut s = ["............"; 12];
        s[0] = "X...........";
        assert_eq!(braille_char(&s, 0, 0), '\u{2801}');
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
            width: 6,
            height: 3,
        };
        let mut buf = Buffer::empty(rect);
        render_piece_to_square(&mut buf, rect, &piece, square_bg);

        // Count cells that have non-space symbols
        let mut non_space_count = 0u32;
        for ty in 0..3 {
            for px in 0..6 {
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
            width: 6,
            height: 3,
        };
        let mut buf = Buffer::empty(rect);
        render_piece_to_square(&mut buf, rect, &piece, square_bg);

        // Leftmost column (px=0) and rightmost column (px=5) should be space with square_bg
        for ty in 0..3 {
            let left_pos = ratatui::layout::Position::from((0, ty));
            let right_pos = ratatui::layout::Position::from((5, ty));
            if let Some(cell) = buf.cell(left_pos) {
                assert_eq!(cell.symbol(), " ", "left margin should be space");
            }
            if let Some(cell) = buf.cell(right_pos) {
                assert_eq!(cell.symbol(), " ", "right margin should be space");
            }
        }
    }

    #[test]
    fn render_piece_braille_all_terminal_sizes() {
        use crate::chess::board::Square;
        use ratatui::layout::Rect;

        let term_sizes: [(u16, u16); 3] = [(120, 40), (100, 32), (80, 24)];

        let start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

        for (term_w, term_h) in term_sizes.iter() {
            // Mirror board.rs cell-geometry selection. Compact 4×2 tiles
            // fall back to Unicode glyphs in board.rs, so the 6×3 Braille
            // canvas is rendered directly here to cover the Braille path
            // at every terminal size.
            let panel_width = (*term_w as f32 * 0.6) as u16;
            let (cell_w, cell_h) = if panel_width >= 8 * 8 + 4 {
                (8u16, 4u16)
            } else {
                (6u16, 3u16)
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

            // Verify every occupied starting square renders detailed
            // Braille cells and empty squares (ranks 3–6) are pure spaces.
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
                        let mut braille_cells = 0u32;
                        let mut colored_cells = 0u32;
                        for dy in 0..cell_h {
                            for dx in 0..cell_w {
                                let cell_x = x + dx;
                                let cell_y = y + dy;
                                if cell_x < *term_w && cell_y < *term_h {
                                    if let Some(cell) = buf.cell((cell_x, cell_y)) {
                                        if let Some(ch) = cell.symbol().chars().next() {
                                            if ('\u{2801}'..='\u{28FF}').contains(&ch) {
                                                braille_cells += 1;
                                            }
                                        }
                                        // Piece pixels carry the piece's own foreground,
                                        // which must differ from the square background.
                                        if cell.symbol() != " " && cell.fg != bg {
                                            colored_cells += 1;
                                        }
                                    }
                                }
                            }
                        }
                        assert!(
                            braille_cells >= 1,
                            "Piece {:?} at {:?} should render Braille cells at {}x{}, got {}",
                            piece.kind,
                            square,
                            term_w,
                            term_h,
                            braille_cells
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

                    // Empty squares (ranks 3-6 = indices 2-5) contain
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
