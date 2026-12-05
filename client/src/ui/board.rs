//! Board widget: high-contrast chessboard with coordinates, legal-move dots,
//! check highlight, last-move tint.
//! Render-only: never mutates `Model`.

use crate::chess::board::{Color as ChessColor, Piece, PieceKind, Square};
use crate::model::Model;
use crate::ui::theme::{
    Role, Theme, BOARD_CHECK, BOARD_CURSOR, BOARD_DARK, BOARD_LAST_MOVE_DARK,
    BOARD_LAST_MOVE_LIGHT, BOARD_LEGAL_CAPTURE, BOARD_LEGAL_EMPTY, BOARD_LIGHT, BOARD_SELECTED,
};
use crate::ui::widgets::GlyphSet;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color as RtColor, Modifier};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

// Terminal character cells are ~2x taller than wide, so a 6x3 cell ratio
// yields a visually square tile.
const BOARD_SIZE: u8 = 8;
const CELL_W: u16 = 6;
const CELL_H: u16 = 3;

/// The board widget renders an 8x8 grid with pieces, coordinates, and highlights.
pub struct BoardWidget;

impl BoardWidget {
    /// Render the board into the given area.
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
        let glyphs = GlyphSet::from_config(model.config.ascii);
        let flipped = !model.board.orientation_white_bottom;
        let cursor = model.board.cursor_square;
        let selection = model.board.selected_square;
        let legal_targets = &model.board.legal_targets;
        let last_move_from = model.board.last_move_from;
        let last_move_to = model.board.last_move_to;
        let in_check = model.board.in_check;

        let title = if model.board.opponent_is_bot {
            format!(" [BOT · {}]", model.board.opponent_name)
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

        let board_w = BOARD_SIZE as u16 * CELL_W;
        let board_h = BOARD_SIZE as u16 * CELL_H;
        let board_x = inner_area.left() + (inner_area.width.saturating_sub(board_w + 4)) / 2;
        let board_y = inner_area.top() + (inner_area.height.saturating_sub(board_h + 2)) / 2;

        // Top file coordinates — centered over each column.
        let mut top = String::with_capacity(board_w as usize);
        for _ in 0..3 {
            top.push(' ');
        }
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            // 6-wide cell: center the letter with 2 spaces on each side.
            top.push(' ');
            top.push(' ');
            top.push(ch);
            top.push(' ');
            top.push(' ');
            top.push(' ');
        }
        let top_rect = Rect {
            x: board_x,
            y: board_y.saturating_sub(1),
            width: board_w,
            height: 1,
        };
        Paragraph::new(Line::from(Span::styled(top, theme.style(Role::Muted))))
            .render(top_rect, buf);

        // Render each rank.
        for rank in 0..8u8 {
            let display_rank = if flipped { rank } else { 7 - rank };
            let rank_label = (b'1' + display_rank) as char;

            // Left rank coordinate — centered vertically on middle row of cell.
            let left_rect = Rect {
                x: board_x.saturating_sub(2),
                y: board_y + (rank as u16) * CELL_H + 1,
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

                let x = board_x + (file as u16) * CELL_W;
                let y = board_y + (rank as u16) * CELL_H;

                let is_light = (display_rank + display_file) % 2 == 0;
                let base_color = if is_light { BOARD_LIGHT } else { BOARD_DARK };
                let mut bg = RtColor::Rgb(base_color.0, base_color.1, base_color.2);

                // Last move tint.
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

                // Check highlight.
                if in_check {
                    if let Some(king_sq) = find_king_square(model, square) {
                        if king_sq == square {
                            bg = RtColor::Rgb(BOARD_CHECK.0, BOARD_CHECK.1, BOARD_CHECK.2);
                        }
                    }
                }

                // Selection highlight.
                if let Some(sel) = selection {
                    if sel == square {
                        bg = RtColor::Rgb(BOARD_SELECTED.0, BOARD_SELECTED.1, BOARD_SELECTED.2);
                    }
                }

                // Cursor highlight.
                if Some(square) == Some(cursor) {
                    bg = RtColor::Rgb(BOARD_CURSOR.0, BOARD_CURSOR.1, BOARD_CURSOR.2);
                }

                // Fill cell background (3 rows).
                let bg_style = theme.style(Role::Bg).bg(bg);
                for dy in 0..CELL_H {
                    let row_rect = Rect {
                        x,
                        y: y + dy,
                        width: CELL_W,
                        height: 1,
                    };
                    Line::from(Span::styled(" ".repeat(CELL_W as usize), bg_style))
                        .render(row_rect, buf);
                }

                // Render piece on middle row of cell, centered horizontally.
                if let Some(piece) = board_piece_at(model, square) {
                    let piece_str = piece_unicode(piece, glyphs == GlyphSet::Unicode);
                    // 6-wide cell: center piece at column 3 (offset 2 from left).
                    let px = x + 2;
                    let py = y + 1;
                    let piece_rect = Rect {
                        x: px,
                        y: py,
                        width: 2,
                        height: 1,
                    };
                    let mut style = theme.style(Role::Fg).bg(bg);
                    if piece.color == ChessColor::White {
                        style = style
                            .fg(RtColor::Rgb(0xFF, 0xFF, 0xFF))
                            .add_modifier(Modifier::BOLD);
                    } else {
                        style = style
                            .fg(RtColor::Rgb(0x11, 0x11, 0x11))
                            .add_modifier(Modifier::BOLD);
                    }
                    Paragraph::new(Span::styled(piece_str, style)).render(piece_rect, buf);
                }

                // Render legal move target dot on middle row.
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
                    let dot_rect = Rect {
                        x: x + 2,
                        y: y + 1,
                        width: 2,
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
                y: board_y + (rank as u16) * CELL_H + 1,
                width: 2,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                format!("{rank_label}"),
                theme.style(Role::Muted),
            )))
            .render(right_rect, buf);
        }

        // Bottom file coordinates — centered under each column.
        let mut bottom = String::with_capacity(board_w as usize);
        for _ in 0..3 {
            bottom.push(' ');
        }
        for file in 0..8u8 {
            let display_file = if flipped { 7 - file } else { file };
            let ch = (b'a' + display_file) as char;
            bottom.push(' ');
            bottom.push(' ');
            bottom.push(ch);
            bottom.push(' ');
            bottom.push(' ');
            bottom.push(' ');
        }
        let bottom_rect = Rect {
            x: board_x,
            y: board_y + board_h,
            width: board_w,
            height: 1,
        };
        Paragraph::new(Line::from(Span::styled(bottom, theme.style(Role::Muted))))
            .render(bottom_rect, buf);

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

fn piece_unicode(piece: Piece, unicode: bool) -> String {
    if unicode {
        match (piece.kind, piece.color) {
            (PieceKind::King, ChessColor::White) => "♔".to_string(),
            (PieceKind::Queen, ChessColor::White) => "♕".to_string(),
            (PieceKind::Rook, ChessColor::White) => "♖".to_string(),
            (PieceKind::Bishop, ChessColor::White) => "♗".to_string(),
            (PieceKind::Knight, ChessColor::White) => "♘".to_string(),
            (PieceKind::Pawn, ChessColor::White) => "♙".to_string(),
            (PieceKind::King, ChessColor::Black) => "♚".to_string(),
            (PieceKind::Queen, ChessColor::Black) => "♛".to_string(),
            (PieceKind::Rook, ChessColor::Black) => "♜".to_string(),
            (PieceKind::Bishop, ChessColor::Black) => "♝".to_string(),
            (PieceKind::Knight, ChessColor::Black) => "♞".to_string(),
            (PieceKind::Pawn, ChessColor::Black) => "♟".to_string(),
        }
    } else {
        piece.symbol().to_string()
    }
}
