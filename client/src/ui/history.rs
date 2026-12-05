//! History panel: compact move list rendered from actual game moves.
//! Render-only: never mutates `Model`.

use crate::model::Model;
use crate::ui::theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

/// The history panel renders the move list from the current game.
pub struct HistoryWidget;

impl HistoryWidget {
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
        let height = area.height as usize;
        let history = &model.board.move_history;

        let mut lines: Vec<Line> = Vec::new();
        if history.is_empty() {
            lines.push(Line::from(Span::styled(
                "— no moves yet —",
                theme.style(Role::Muted),
            )));
        } else {
            // Render moves in pairs: "1. e4 e5  2. Nf3 Nc6  ..."
            for (i, chunk) in history.chunks(2).enumerate() {
                let move_num = i + 1;
                let mut line = format!("{move_num}. ");
                for mv in chunk {
                    line.push_str(mv);
                    line.push(' ');
                }
                // Trim trailing space.
                line.pop();
                let style = if i % 2 == 0 { Role::Fg } else { Role::Muted };
                lines.push(Line::from(Span::styled(line, theme.style(style))));
            }
        }

        for (i, line) in lines.into_iter().enumerate() {
            if i >= height {
                break;
            }
            let line_rect = Rect {
                x: area.left(),
                y: area.top() + i as u16,
                width: area.width,
                height: 1,
            };
            line.render(line_rect, buf);
        }
    }
}
