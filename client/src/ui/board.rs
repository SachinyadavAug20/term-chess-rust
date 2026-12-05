//! Board widget: high-contrast chessboard with coordinates, legal-move dots,
//! check highlight, move flash, and 2.5D sub-pixel piece sprites.
//! Render-only: never mutates `Model`.

use crate::chess::board::{Color as ChessColor, Piece, PieceKind, Square};
use crate::config::PieceStyle;
use crate::model::Model;
use crate::ui::pieces::render_piece_to_square;
use crate::ui::theme::{
    Role, Theme, BOARD_CHECK, BOARD_CURSOR, BOARD_DARK, BOARD_FLASH, BOARD_LAST_MOVE_DARK,
    BOARD_LAST_MOVE_LIGHT, BOARD_LEGAL_CAPTURE, BOARD_LEGAL_EMPTY, BOARD_LIGHT, BOARD_SELECTED,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Modifier};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

// Terminal character cells are ~2x taller than wide.
// Cell sizes:
//   Large:  8 cols × 4 rows → 8×8 pixel canvas per square
//   Medium: 6 cols × 3 rows → 6×6 pixel canvas per square
//   Compact: 4 cols × 2 rows → fallback to Unicode glyphs
const BOARD_SIZE: u8 = 8;
const CELL_W_LARGE: u16 = 8;
const CELL_H_LARGE: u16 = 4;
const CELL_W_MEDIUM: u16 = 6;
const CELL_H_MEDIUM: u16 = 3;
const CELL_W_COMPACT: u16 = 4;
const CELL_H_COMPACT: u16 = 2;

/// Selected cell geometry based on available width.
#[derive(Clone, Copy)]
struct CellGeom {
    cell_w: u16,
    cell_h: u16,
}

/// Choose cell geometry to fill the panel while staying visually square (2:1 col:row).
fn pick_cell_geometry(inner_width: u16) -> CellGeom {
    // Board needs 8 * cell_w columns + 4 padding (2 on each side).
    if inner_width >= 8 * CELL_W_LARGE + 4 {
        CellGeom {
            cell_w: CELL_W_LARGE,
            cell_h: CELL_H_LARGE,
        }
    } else if inner_width >= 8 * CELL_W_MEDIUM + 4 {
        CellGeom {
            cell_w: CELL_W_MEDIUM,
            cell_h: CELL_H_MEDIUM,
        }
    } else {
        CellGeom {
            cell_w: CELL_W_COMPACT,
            cell_h: CELL_H_COMPACT,
        }
    }
}

/// The board widget renders an 8x8 grid with pieces, coordinates, and highlights.
pub struct BoardWidget;

impl BoardWidget {
    /// Render the board into the given area.
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
        let _ascii = model.config.ascii;
        let flipped = !model.board.orientation_white_bottom;
        let cursor = model.board.cursor_square;
        let selection = model.board.selected_square;
        let legal_targets = &model.board.legal_targets;
        let last_move_from = model.board.last_move_from;
        let last_move_to = model.board.last_move_to;
        let in_check = model.board.in_check;
        let flash_from = model.board.move_flash_from;
        let flash_to = model.board.move_flash_to;

        let title = if model.board.opponent_is_bot {
            if model.config.offline {
                format!(" [OFFLINE BOT · {}]", model.board.opponent_name)
            } else {
                format!(" [BOT · {}]", model.board.opponent_name)
            }
        } else {
            " board ".to_string()
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.style(Role::Border))
            .title(Span::styled(title, theme.style(Role::Accent)))
            .title_style(theme.style(Role::Accent));
        let inner_area = block.inner(area);
        block.render(area, buf);

        let geom = pick_cell_geometry(inner_area.width);
        let use_2d = geom.cell_h >= 3; // 2.5D rendering needs at least 3 rows

        let board_w = BOARD_SIZE as u16 * geom.cell_w;
        let board_h = BOARD_SIZE as u16 * geom.cell_h;
        let board_x = inner_area.left() + (inner_area.width.saturating_sub(board_w + 4)) / 2;
        let board_y = inner_area.top() + (inner_area.height.saturating_sub(board_h + 2)) / 2;

        // Top file coordinates — centered exactly over each column.
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = board_x + (file as u16) * geom.cell_w + geom.cell_w / 2;
            let rect = Rect {
                x: cx,
                y: board_y.saturating_sub(1),
                width: 1,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                ch.to_string(),
                theme.style(Role::Muted),
            )))
            .render(rect, buf);
        }

        // Render each rank.
        for rank in 0..8u8 {
            let display_rank = if flipped { rank } else { 7 - rank };
            let rank_label = (b'1' + display_rank) as char;

            // Left rank coordinate — centered vertically on middle row of cell.
            let left_y = board_y + (rank as u16) * geom.cell_h + geom.cell_h / 2;
            let left_rect = Rect {
                x: board_x.saturating_sub(2),
                y: left_y,
                width: 2,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                format!("{rank_label}"),
                theme.style(Role::Muted),
            )))
            .render(left_rect, buf);

            for file in 0..8u8 {
                let display_file = if flipped { 7 - file } else { file };
                let sq_idx = (display_rank * 8 + display_file) as usize;
                let square = Square(sq_idx as u8);

                let x = board_x + (file as u16) * geom.cell_w;
                let y = board_y + (rank as u16) * geom.cell_h;

                let is_light = (display_rank + display_file) % 2 == 0;
                let base_color = if is_light { BOARD_LIGHT } else { BOARD_DARK };
                let mut bg = RtColor::Rgb(base_color.0, base_color.1, base_color.2);

                // Move flash (amber tint).
                if let Some(f) = flash_from {
                    if f == square {
                        bg = RtColor::Rgb(BOARD_FLASH.0, BOARD_FLASH.1, BOARD_FLASH.2);
                    }
                }
                if let Some(t) = flash_to {
                    if t == square {
                        bg = RtColor::Rgb(BOARD_FLASH.0, BOARD_FLASH.1, BOARD_FLASH.2);
                    }
                }

                // Last move tint (olive/ochre).
                if let Some(from) = last_move_from {
                    if from == square {
                        let lm_color = if is_light {
                            BOARD_LAST_MOVE_LIGHT
                        } else {
                            BOARD_LAST_MOVE_DARK
                        };
                        bg = RtColor::Rgb(lm_color.0, lm_color.1, lm_color.2);
                    }
                }
                if let Some(to) = last_move_to {
                    if to == square {
                        let lm_color = if is_light {
                            BOARD_LAST_MOVE_LIGHT
                        } else {
                            BOARD_LAST_MOVE_DARK
                        };
                        bg = RtColor::Rgb(lm_color.0, lm_color.1, lm_color.2);
                    }
                }

                // Check highlight (crimson on king).
                if in_check {
                    if let Some(king_sq) = find_king_square(model, square) {
                        if king_sq == square {
                            bg = RtColor::Rgb(BOARD_CHECK.0, BOARD_CHECK.1, BOARD_CHECK.2);
                        }
                    }
                }

                // Selection highlight (amber).
                if let Some(sel) = selection {
                    if sel == square {
                        bg = RtColor::Rgb(BOARD_SELECTED.0, BOARD_SELECTED.1, BOARD_SELECTED.2);
                    }
                }

                // Cursor highlight (gold).
                if Some(square) == Some(cursor) {
                    bg = RtColor::Rgb(BOARD_CURSOR.0, BOARD_CURSOR.1, BOARD_CURSOR.2);
                }

                // Fill cell background.
                let bg_style = theme.style(Role::Bg).bg(bg);
                for dy in 0..geom.cell_h {
                    let row_rect = Rect {
                        x,
                        y: y + dy,
                        width: geom.cell_w,
                        height: 1,
                    };
                    Line::from(Span::styled(" ".repeat(geom.cell_w as usize), bg_style))
                        .render(row_rect, buf);
                }

                // Render piece using Braille sub-pixel renderer or fallback Unicode glyph.
                if let Some(piece) = board_piece_at(model, square) {
                    match model.config.piece_style {
                        PieceStyle::Braille if use_2d => {
                            let cell_rect = Rect {
                                x,
                                y,
                                width: geom.cell_w,
                                height: geom.cell_h,
                            };
                            render_piece_to_square(buf, cell_rect, &piece, bg);
                        }
                        _ => {
                            // Compact: centered bold Unicode/ASCII glyph.
                            let glyph = match model.config.piece_style {
                                PieceStyle::Ascii => match (piece.kind, piece.color) {
                                    (PieceKind::King, ChessColor::White) => "K",
                                    (PieceKind::Queen, ChessColor::White) => "Q",
                                    (PieceKind::Rook, ChessColor::White) => "R",
                                    (PieceKind::Bishop, ChessColor::White) => "B",
                                    (PieceKind::Knight, ChessColor::White) => "N",
                                    (PieceKind::Pawn, ChessColor::White) => "P",
                                    (PieceKind::King, ChessColor::Black) => "k",
                                    (PieceKind::Queen, ChessColor::Black) => "q",
                                    (PieceKind::Rook, ChessColor::Black) => "r",
                                    (PieceKind::Bishop, ChessColor::Black) => "b",
                                    (PieceKind::Knight, ChessColor::Black) => "n",
                                    (PieceKind::Pawn, ChessColor::Black) => "p",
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
                            let body_color = if piece.color == ChessColor::White {
                                RtColor::Rgb(0xFF, 0xFF, 0xFF)
                            } else {
                                RtColor::Rgb(0x11, 0x11, 0x11)
                            };
                            let px = x + geom.cell_w / 2;
                            let py = y + geom.cell_h / 2;
                            let piece_rect = Rect {
                                x: px,
                                y: py,
                                width: 1,
                                height: 1,
                            };
                            let mut style = theme.style(Role::Fg).fg(body_color).bg(bg);
                            style = style.add_modifier(Modifier::BOLD);
                            Paragraph::new(Span::styled(glyph, style)).render(piece_rect, buf);
                        }
                    }
                }

                // Render legal move target on middle row.
                if legal_targets.contains(&square) {
                    let has_piece = board_piece_at(model, square).is_some();
                    let dot_color = if has_piece {
                        RtColor::Rgb(
                            BOARD_LEGAL_CAPTURE.0,
                            BOARD_LEGAL_CAPTURE.1,
                            BOARD_LEGAL_CAPTURE.2,
                        )
                    } else {
                        RtColor::Rgb(
                            BOARD_LEGAL_EMPTY.0,
                            BOARD_LEGAL_EMPTY.1,
                            BOARD_LEGAL_EMPTY.2,
                        )
                    };
                    let dot = if has_piece { "⬤" } else { "●" };
                    let dot_x = x + geom.cell_w / 2;
                    let dot_y = y + geom.cell_h / 2;
                    let dot_rect = Rect {
                        x: dot_x,
                        y: dot_y,
                        width: 1,
                        height: 1,
                    };
                    Paragraph::new(Span::styled(
                        dot,
                        theme.style(Role::Fg).fg(dot_color).bg(bg),
                    ))
                    .render(dot_rect, buf);
                }
            }

            // Right rank coordinate — centered vertically.
            let right_rect = Rect {
                x: board_x + board_w,
                y: left_y,
                width: 2,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                format!("{rank_label}"),
                theme.style(Role::Muted),
            )))
            .render(right_rect, buf);
        }

        // Bottom file coordinates — centered exactly under each column.
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            let cx = board_x + (file as u16) * geom.cell_w + geom.cell_w / 2;
            let rect = Rect {
                x: cx,
                y: board_y + board_h,
                width: 1,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                ch.to_string(),
                theme.style(Role::Muted),
            )))
            .render(rect, buf);
        }

        // Thinking indicator.
        if model.board.bot_thinking && model.board.opponent_is_bot {
            let think_txt = format!(" {} is thinking...", model.board.opponent_name);
            let think_rect = Rect {
                x: board_x,
                y: board_y + board_h + 1,
                width: inner_area.width,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                think_txt,
                theme.style(Role::Accent),
            )))
            .render(think_rect, buf);
        }

        // Turn indicator.
        let turn_txt = if model.board.my_color == Some(model.board.side_to_move) {
            " Your turn "
        } else {
            " Opponent's turn "
        };
        let turn_role = if model.board.my_color == Some(model.board.side_to_move) {
            Role::Success
        } else {
            Role::Muted
        };
        let turn_rect = Rect {
            x: board_x,
            y: board_y + board_h + 2,
            width: inner_area.width,
            height: 1,
        };
        Paragraph::new(Line::from(Span::styled(turn_txt, theme.style(turn_role))))
            .render(turn_rect, buf);

        // Promotion picker hint.
        if model.board.promotion_overlay {
            let promo_txt = " [Q] Queen   [R] Rook   [B] Bishop   [N] Knight ";
            let promo_rect = Rect {
                x: board_x,
                y: board_y + board_h + 3,
                width: inner_area.width,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                promo_txt,
                theme.style(Role::Accent),
            )))
            .render(promo_rect, buf);
        }
    }
}

/// Look up the piece at a square by parsing the FEN in the model.
fn board_piece_at(model: &Model, square: Square) -> Option<Piece> {
    let board = crate::chess::board::parse_fen(&model.board.fen).ok()?;
    board.piece_at(square)
}

/// Find a king on the given square (for check highlighting).
fn find_king_square(model: &Model, square: Square) -> Option<Square> {
    let board = crate::chess::board::parse_fen(&model.board.fen).ok()?;
    if let Some(piece) = board.piece_at(square) {
        if piece.kind == PieceKind::King {
            return Some(square);
        }
    }
    None
}
