//! Board widget: renders an 8x8 chess board with orientation, highlights,
//! glyph sets, and cursor. Render-only: never mutates `Model`.

use crate::chess::board::{Color, Piece, PieceKind, Square};
use crate::model::Model;
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{frame, GlyphSet};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::prelude::Stylize;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

const BOARD_SIZE: u8 = 8;

/// The board widget renders an 8x8 grid with pieces and highlights.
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
        let pending = model.board.pending_move.as_ref();

        let inner = if model.board.opponent_is_bot {
            frame(
                buf,
                area,
                Some(&format!(" [BOT · {}]", model.board.opponent_name)),
                theme.style(Role::Accent),
            )
        } else {
            frame(buf, area, Some("board"), theme.style(Role::Accent))
        };
        let cell_w = inner.width / BOARD_SIZE as u16;
        let cell_h = inner.height / BOARD_SIZE as u16;

        for rank in 0..8u8 {
            for file in 0..8u8 {
                let sq_idx = if flipped {
                    ((7 - rank) * 8 + (7 - file)) as usize
                } else {
                    (rank * 8 + file) as usize
                };
                let square = Square(sq_idx as u8);

                let x = inner.left() + (file as u16) * cell_w;
                let y = inner.top() + (rank as u16) * cell_h;
                let cell_rect = Rect {
                    x,
                    y,
                    width: cell_w,
                    height: cell_h,
                };

                let is_light = (rank + file) % 2 == 0;
                let mut style = if is_light {
                    theme.style(Role::Bg)
                } else {
                    theme.style(Role::Muted)
                };

                if Some(square) == Some(cursor) {
                    style = style.reversed();
                }
                if let Some(sel) = selection {
                    if sel == square {
                        style = theme.style(Role::Highlight);
                    }
                }
                if legal_targets.contains(&square) {
                    style = theme.style(Role::Success);
                }
                if let Some(from) = last_move_from {
                    if from == square {
                        style = theme.style(Role::Warn);
                    }
                }
                if let Some(to) = last_move_to {
                    if to == square {
                        style = theme.style(Role::Warn);
                    }
                }
                if in_check {
                    if let Some(king_sq) = find_king_square(model, square) {
                        if king_sq == square {
                            style = theme.style(Role::Error);
                        }
                    }
                }
                if let Some(pm) = pending {
                    if pm.from == square || pm.to == square {
                        style = theme.style(Role::Warn);
                    }
                }

                let bg_line = Line::from(Span::styled(" ".repeat(cell_w as usize), style));
                bg_line.render(cell_rect, buf);

                if let Some(piece) = board_piece_at(model, square) {
                    let piece_str = piece_unicode(piece, glyphs == GlyphSet::Unicode);
                    let x_offset = (cell_w.saturating_sub(piece_str.len() as u16)) / 2;
                    let y_offset = cell_h / 2;
                    let piece_rect = Rect {
                        x: cell_rect.left() + x_offset,
                        y: cell_rect.top() + y_offset,
                        width: cell_w,
                        height: 1,
                    };
                    Paragraph::new(Span::styled(piece_str, theme.style(Role::Fg)))
                        .render(piece_rect, buf);
                }
            }
        }

        // Thinking indicator while the bot is considering its move.
        if model.board.bot_thinking && model.board.opponent_is_bot {
            let think_txt = format!(" {} is thinking...", model.board.opponent_name);
            let think_rect = Rect {
                x: inner.left(),
                y: inner.bottom(),
                width: inner.width,
                height: 1,
            };
            Paragraph::new(Line::from(Span::styled(
                think_txt,
                theme.style(Role::Accent),
            )))
            .render(think_rect, buf);
        }
    }
}

/// Look up the piece at a square by parsing the FEN in the model.
fn board_piece_at(model: &Model, square: Square) -> Option<Piece> {
    let board = crate::chess::board::parse_fen(&model.board.fen).ok()?;
    board.piece_at(square)
}

/// Find the king square for the side to move (simplified: just check if this square has a king).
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
            (PieceKind::King, Color::White) => "♔".to_string(),
            (PieceKind::Queen, Color::White) => "♕".to_string(),
            (PieceKind::Rook, Color::White) => "♖".to_string(),
            (PieceKind::Bishop, Color::White) => "♗".to_string(),
            (PieceKind::Knight, Color::White) => "♘".to_string(),
            (PieceKind::Pawn, Color::White) => "♙".to_string(),
            (PieceKind::King, Color::Black) => "♚".to_string(),
            (PieceKind::Queen, Color::Black) => "♛".to_string(),
            (PieceKind::Rook, Color::Black) => "♜".to_string(),
            (PieceKind::Bishop, Color::Black) => "♝".to_string(),
            (PieceKind::Knight, Color::Black) => "♞".to_string(),
            (PieceKind::Pawn, Color::Black) => "♟".to_string(),
        }
    } else {
        piece.symbol().to_string()
    }
}
