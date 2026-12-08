//! Board widget: high-contrast chessboard with coordinates, legal-move dots,
//! capture brackets, check highlight, last-move tint, and Braille/Unicode/
//! half-block piece rendering. Board colours come from the active skin.
//!
//! Render-only: never mutates `Model`.

use crate::chess::board::{Color as ChessColor, Piece, PieceKind, Square};
use crate::config::PieceStyle;
use crate::model::Model;
use crate::ui::pieces::{render_block_piece, render_piece_to_square};
use crate::ui::theme::{BoardPalette, Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Modifier};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Widget};

const BOARD_SIZE: u8 = 8;

/// Cell geometry for one board square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellGeom {
    pub cell_w: u16,
    pub cell_h: u16,
}

/// Resolved board geometry within a panel.
#[derive(Debug, Clone, Copy)]
pub struct BoardGeometry {
    pub board_x: u16,
    pub board_y: u16,
    pub board_w: u16,
    pub board_h: u16,
    pub cell_w: u16,
    pub cell_h: u16,
    pub flipped: bool,
}

/// Choose the largest geometry that fits, prioritising the detailed Braille
/// tiles at large sizes and falling back to Unicode glyphs when compact.
fn pick_cell_geometry(inner_w: u16, inner_h: u16) -> CellGeom {
    let candidates = [(8u16, 4u16), (6, 3), (4, 2)];
    for (cell_w, cell_h) in candidates {
        if inner_w >= 8 * cell_w + 4 && inner_h >= 8 * cell_h + 2 {
            return CellGeom { cell_w, cell_h };
        }
    }
    CellGeom {
        cell_w: 4,
        cell_h: 2,
    }
}

fn inner_of(panel: Rect) -> Rect {
    Rect {
        x: panel.x.saturating_add(1),
        y: panel.y.saturating_add(1),
        width: panel.width.saturating_sub(2),
        height: panel.height.saturating_sub(2),
    }
}

/// Compute board geometry from the board panel area (including its frame).
pub fn geometry(panel: Rect, model: &Model) -> BoardGeometry {
    let inner = inner_of(panel);
    let geom = pick_cell_geometry(inner.width, inner.height);
    let board_w = BOARD_SIZE as u16 * geom.cell_w;
    let board_h = BOARD_SIZE as u16 * geom.cell_h;
    let board_x = inner
        .left()
        .saturating_add(inner.width.saturating_sub(board_w) / 2);
    let board_y = inner
        .top()
        .saturating_add(inner.height.saturating_sub(board_h + 2) / 2 + 1);
    BoardGeometry {
        board_x,
        board_y,
        board_w,
        board_h,
        cell_w: geom.cell_w,
        cell_h: geom.cell_h,
        flipped: !model.board.orientation_white_bottom,
    }
}

/// Screen cell rect for a board square, used by animations and mouse input.
pub fn square_rect(panel: Rect, model: &Model, sq: Square) -> Option<Rect> {
    let g = geometry(panel, model);
    if g.cell_w == 0 || g.cell_h == 0 {
        return None;
    }
    let display_file = sq.file();
    let display_rank = sq.rank();
    let file = if g.flipped {
        7 - display_file
    } else {
        display_file
    };
    let rank = if g.flipped {
        display_rank
    } else {
        7 - display_rank
    };
    Some(Rect {
        x: g.board_x + file as u16 * g.cell_w,
        y: g.board_y + rank as u16 * g.cell_h,
        width: g.cell_w,
        height: g.cell_h,
    })
}

/// Map a terminal cell to a board square, if it lands inside the board.
pub fn square_at(panel: Rect, model: &Model, col: u16, row: u16) -> Option<Square> {
    let g = geometry(panel, model);
    if g.cell_w == 0 || g.cell_h == 0 {
        return None;
    }
    if col < g.board_x
        || col >= g.board_x + g.board_w
        || row < g.board_y
        || row >= g.board_y + g.board_h
    {
        return None;
    }
    let file = (col - g.board_x) / g.cell_w;
    let rank = (row - g.board_y) / g.cell_h;
    if file >= 8 || rank >= 8 {
        return None;
    }
    let display_file = if g.flipped { 7 - file } else { file };
    let display_rank = if g.flipped { rank } else { 7 - rank };
    Some(Square((display_rank * 8 + display_file) as u8))
}

fn rgb(theme: &UiPalette, triple: (u8, u8, u8)) -> RtColor {
    theme.rgb(triple)
}

fn piece_at(model: &Model, square: Square) -> Option<Piece> {
    model.board.board().piece_at(square)
}

fn king_square(model: &Model) -> Option<Square> {
    use crate::chess::engine::Engine;
    let engine = Engine::from_fen_or_start(&model.board.fen);
    engine.king_square(model.board.side_to_move)
}

/// The board widget renders an 8×8 grid with pieces, coordinates, highlights.
pub struct BoardWidget;

impl BoardWidget {
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
        let flipped = !model.board.orientation_white_bottom;
        let cursor = model.board.cursor_square;
        let selection = model.board.selected_square;
        let legal_targets = &model.board.legal_targets;
        let last_move_from = model.board.last_move_from;
        let last_move_to = model.board.last_move_to;
        let in_check = model.board.in_check;
        let flash_active = model
            .board
            .move_flash_at
            .map(|t| t.elapsed().as_millis() < 180)
            .unwrap_or(false);
        let flash_from = model.board.move_flash_from;
        let flash_to = model.board.move_flash_to;
        let palette = model.board.board_skin.palette();

        let title = if model.board.opponent_is_bot {
            if model.config.offline {
                format!(" ♟ offline · {} ", model.board.opponent_name)
            } else {
                format!(" ♟ [BOT · {}] ", model.board.opponent_name)
            }
        } else {
            format!(" ♟ board · {} ", model.board.board_skin.name())
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(theme.style(Role::Border))
            .title(Span::styled(title, theme.style(Role::Accent)))
            .title_style(theme.style(Role::Accent));
        let inner = block.inner(area);
        block.render(area, buf);

        let g = geometry(area, model);
        if g.board_w == 0 || g.board_h == 0 {
            return;
        }
        let use_braille = g.cell_h >= 3;

        // Top file coordinates.
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = g.board_x + file as u16 * g.cell_w + g.cell_w / 2;
            if cx < inner.right() {
                Paragraph::new(Line::from(Span::styled(
                    ch.to_string(),
                    theme.style(Role::Muted),
                )))
                .render(
                    Rect {
                        x: cx,
                        y: g.board_y.saturating_sub(1),
                        width: 1,
                        height: 1,
                    },
                    buf,
                );
            }
        }

        for rank in 0..8u8 {
            let display_rank = if flipped { rank } else { 7 - rank };
            let rank_label = (b'1' + display_rank) as char;
            let left_y = g.board_y + rank as u16 * g.cell_h + g.cell_h / 2;

            if g.board_x >= 2 {
                Paragraph::new(Line::from(Span::styled(
                    format!("{rank_label}"),
                    theme.style(Role::Muted),
                )))
                .render(
                    Rect {
                        x: g.board_x - 2,
                        y: left_y,
                        width: 2,
                        height: 1,
                    },
                    buf,
                );
            }

            for file in 0..8u8 {
                let display_file = if flipped { 7 - file } else { file };
                let square = Square(display_rank * 8 + display_file);
                let x = g.board_x + file as u16 * g.cell_w;
                let y = g.board_y + rank as u16 * g.cell_h;

                let is_light = (display_rank + display_file) % 2 == 0;
                let base = if is_light {
                    palette.light
                } else {
                    palette.dark
                };
                let mut bg = rgb(theme, base);

                if flash_active && (flash_from == Some(square) || flash_to == Some(square)) {
                    bg = rgb(theme, palette.flash);
                }
                if last_move_from == Some(square) || last_move_to == Some(square) {
                    let lm = if is_light {
                        palette.last_move_light
                    } else {
                        palette.last_move_dark
                    };
                    bg = rgb(theme, lm);
                }
                if in_check && king_square(model) == Some(square) {
                    bg = rgb(theme, palette.check);
                }
                if selection == Some(square) {
                    bg = rgb(theme, palette.selected);
                }
                if cursor == square {
                    bg = rgb(theme, palette.cursor);
                }

                let bg_style = theme.style(Role::Bg).bg(bg);
                for dy in 0..g.cell_h {
                    Line::from(Span::styled(" ".repeat(g.cell_w as usize), bg_style)).render(
                        Rect {
                            x,
                            y: y + dy,
                            width: g.cell_w,
                            height: 1,
                        },
                        buf,
                    );
                }

                if let Some(piece) = piece_at(model, square) {
                    let cell_rect = Rect {
                        x,
                        y,
                        width: g.cell_w,
                        height: g.cell_h,
                    };
                    match model.config.piece_style {
                        PieceStyle::Braille if use_braille => {
                            render_piece_to_square(buf, cell_rect, &piece, bg);
                        }
                        PieceStyle::Block if g.cell_w >= 8 && g.cell_h >= 4 => {
                            render_block_piece(buf, cell_rect, &piece, bg);
                        }
                        PieceStyle::Block => {
                            render_block_fallback(buf, cell_rect, &piece, bg, theme);
                        }
                        PieceStyle::Unicode | PieceStyle::Ascii => {
                            render_glyph(
                                buf,
                                cell_rect,
                                &piece,
                                bg,
                                theme,
                                model.config.piece_style,
                            );
                        }
                        PieceStyle::Braille => {
                            // Too small for Braille: fall back to the Unicode glyph.
                            render_glyph(buf, cell_rect, &piece, bg, theme, PieceStyle::Unicode);
                        }
                    }
                }

                if legal_targets.contains(&square) {
                    let has_piece = piece_at(model, square).is_some();
                    if has_piece {
                        // Capture brackets in red.
                        let color = rgb(theme, palette.legal_capture);
                        let style = theme.style(Role::Fg).fg(color).bg(bg);
                        let y = y + g.cell_h / 2;
                        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
                            cell.set_symbol("[");
                            cell.set_style(style);
                        }
                        let rx = x + g.cell_w.saturating_sub(1);
                        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((rx, y))) {
                            cell.set_symbol("]");
                            cell.set_style(style);
                        }
                    } else {
                        let color = rgb(theme, palette.legal_empty);
                        let dot = "●";
                        let dx = x + g.cell_w / 2;
                        let dy = y + g.cell_h / 2;
                        Paragraph::new(Span::styled("", theme.style(Role::Fg))).render(
                            Rect {
                                x: dx,
                                y: dy,
                                width: 1,
                                height: 1,
                            },
                            buf,
                        );
                        Paragraph::new(Span::styled(dot, theme.style(Role::Fg).fg(color).bg(bg)))
                            .render(
                                Rect {
                                    x: dx,
                                    y: dy,
                                    width: 1,
                                    height: 1,
                                },
                                buf,
                            );
                    }
                }
            }
        }

        // Bottom file coordinates.
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = g.board_x + file as u16 * g.cell_w + g.cell_w / 2;
            if cx < inner.right() {
                Paragraph::new(Line::from(Span::styled(
                    ch.to_string(),
                    theme.style(Role::Muted),
                )))
                .render(
                    Rect {
                        x: cx,
                        y: g.board_y + g.board_h,
                        width: 1,
                        height: 1,
                    },
                    buf,
                );
            }
        }

        // Promotion picker hint.
        if model.board.promotion_overlay {
            let hint = " [Q] Queen  [R] Rook  [B] Bishop  [N] Knight ";
            let rect = Rect {
                x: g.board_x,
                y: g.board_y + g.board_h + 1,
                width: inner.width.min(g.board_w + 4),
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(hint, theme.style(Role::Accent))))
                .render(rect, buf);
        }

        // Pending square-typing file, e.g. `e_`.
        if let Some(file) = model.board.square_typing_file {
            let hint = format!(" {file}_ ");
            let rect = Rect {
                x: inner.left(),
                y: inner.bottom().saturating_sub(1),
                width: hint.len() as u16,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(hint, theme.style(Role::Highlight))))
                .render(rect, buf);
        }

        // 1-column material advantage bar, toggled with `E`.
        if model.board.show_material {
            render_material_bar(buf, inner, g, model, theme, &palette);
        }

        // Check banner.
        if in_check {
            let banner = " CHECK! ";
            let w = banner.chars().count() as u16;
            let x = g.board_x + g.board_w.saturating_sub(w) / 2;
            let y = if g.board_y > inner.top() {
                g.board_y - 1
            } else {
                g.board_y
            };
            Paragraph::new(Line::from(Span::styled(
                banner,
                theme
                    .style(Role::Error)
                    .fg(RtColor::Rgb(0xFF, 0xFF, 0xFF))
                    .bg(rgb(theme, palette.check))
                    .add_modifier(Modifier::BOLD),
            )))
            .render(
                Rect {
                    x,
                    y,
                    width: w,
                    height: 1,
                },
                buf,
            );
        }
    }
}

/// Draw the 1-column material advantage bar just to the right of the board.
fn render_material_bar(
    buf: &mut Buffer,
    inner: Rect,
    g: BoardGeometry,
    model: &Model,
    theme: &UiPalette,
    palette: &BoardPalette,
) {
    use crate::chess::engine::Engine;
    let engine = Engine::from_fen_or_start(&model.board.fen);
    let balance = engine.material_balance();
    if balance == 0 {
        return;
    }
    let x = g.board_x + g.board_w + 1;
    if x >= inner.right() {
        return;
    }
    let units = (balance.abs() / 100).min(g.board_h as i32) as u16;
    let (start_y, color) = if balance > 0 {
        // White ahead: fill from the bottom up in ivory.
        (
            g.board_y + g.board_h - units,
            RtColor::Rgb(0xFF, 0xFF, 0xFF),
        )
    } else {
        // Black ahead: fill from the top down in obsidian.
        (g.board_y, RtColor::Rgb(0x11, 0x11, 0x11))
    };
    let _ = palette;
    for i in 0..units {
        let y = start_y + i;
        if y >= g.board_y + g.board_h {
            break;
        }
        if let Some(cell) = buf.cell_mut(ratatui::layout::Position::from((x, y))) {
            cell.set_symbol("█");
            cell.set_style(theme.style(Role::Fg).fg(color));
        }
    }
}

fn render_glyph(
    buf: &mut Buffer,
    cell_rect: Rect,
    piece: &Piece,
    bg: RtColor,
    theme: &UiPalette,
    style: PieceStyle,
) {
    // ASCII uses bracketed letters (`[K]` / `[q]`) so pieces read clearly in
    // terminals without Unicode or Braille fonts. Unicode keeps single glyphs.
    let glyph = match style {
        PieceStyle::Ascii => match (piece.kind, piece.color) {
            (PieceKind::King, ChessColor::White) => "[K]",
            (PieceKind::Queen, ChessColor::White) => "[Q]",
            (PieceKind::Rook, ChessColor::White) => "[R]",
            (PieceKind::Bishop, ChessColor::White) => "[B]",
            (PieceKind::Knight, ChessColor::White) => "[N]",
            (PieceKind::Pawn, ChessColor::White) => "[P]",
            (PieceKind::King, ChessColor::Black) => "[k]",
            (PieceKind::Queen, ChessColor::Black) => "[q]",
            (PieceKind::Rook, ChessColor::Black) => "[r]",
            (PieceKind::Bishop, ChessColor::Black) => "[b]",
            (PieceKind::Knight, ChessColor::Black) => "[n]",
            (PieceKind::Pawn, ChessColor::Black) => "[p]",
        },
        _ => match (piece.kind, piece.color) {
            (PieceKind::King, ChessColor::White) => "♔",
            (PieceKind::Queen, ChessColor::White) => "♕",
            (PieceKind::Rook, ChessColor::White) => "♖",
            (PieceKind::Bishop, ChessColor::White) => "♗",
            (PieceKind::Knight, ChessColor::White) => "♘",
            (PieceKind::Pawn, ChessColor::White) => "♙",
            (PieceKind::King, ChessColor::Black) => "♚",
            (PieceKind::Queen, ChessColor::Black) => "♛",
            (PieceKind::Rook, ChessColor::Black) => "♜",
            (PieceKind::Bishop, ChessColor::Black) => "♝",
            (PieceKind::Knight, ChessColor::Black) => "♞",
            (PieceKind::Pawn, ChessColor::Black) => "♟",
        },
    };
    let body_color = if std::env::var("NO_COLOR").is_ok() {
        RtColor::Reset
    } else if piece.color == ChessColor::White {
        RtColor::Rgb(0xFF, 0xFF, 0xFF)
    } else {
        RtColor::Rgb(0x11, 0x11, 0x11)
    };
    let glyph_w = glyph.chars().count() as u16;
    let px = cell_rect.left() + cell_rect.width.saturating_sub(glyph_w) / 2;
    let py = cell_rect.top() + cell_rect.height / 2;
    let mut style = theme.style(Role::Fg).fg(body_color).bg(bg);
    style = style.add_modifier(Modifier::BOLD);
    Paragraph::new(Span::styled(glyph, style)).render(
        Rect {
            x: px,
            y: py,
            width: glyph_w.max(1),
            height: 1,
        },
        buf,
    );
}

fn render_block_fallback(
    buf: &mut Buffer,
    cell_rect: Rect,
    piece: &Piece,
    bg: RtColor,
    theme: &UiPalette,
) {
    // Very small tiles: a centred bold glyph rather than half-block art.
    render_glyph(buf, cell_rect, piece, bg, theme, PieceStyle::Unicode);
}

/// Expose the skin palette for the sidebar/status widgets.
pub fn active_palette(model: &Model) -> BoardPalette {
    model.board.board_skin.palette()
}
