//! History panel: two-column SAN move table with auto-scroll and a
//! highlight on the latest ply. Render-only: never mutates `Model`.

use crate::model::Model;
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Widget};

/// The history panel renders the move list from the current game.
pub struct HistoryWidget;

const MOVE_COL_WIDTH: usize = 9;

impl HistoryWidget {
    pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(theme.style(Role::Border))
            .title(Span::styled(" moves ", theme.style(Role::Accent)));
        let inner = block.inner(area);
        block.render(area, buf);

        let history = &model.board.move_history;
        if history.is_empty() {
            Line::from(Span::styled("— no moves yet —", theme.style(Role::Muted))).render(
                Rect {
                    x: inner.left(),
                    y: inner.top(),
                    width: inner.width,
                    height: 1,
                },
                buf,
            );
            return;
        }

        let max_rows = inner.height as usize;
        if max_rows == 0 || inner.width == 0 {
            return;
        }
        let total_rows = history.len().div_ceil(2);
        let start_row = total_rows.saturating_sub(max_rows);
        let ply_count = history.len();

        for (screen_row, row_idx) in (start_row..total_rows).enumerate() {
            if screen_row >= max_rows {
                break;
            }
            let white_ply = row_idx * 2;
            let black_ply = white_ply + 1;

            let mut spans: Vec<Span> = Vec::new();
            spans.push(Span::styled(
                format!("{:>3}. ", row_idx + 1),
                theme.style(Role::Muted),
            ));
            spans.push(ply_span(
                history.get(white_ply),
                white_ply,
                ply_count,
                theme,
            ));
            spans.push(Span::raw("  "));
            spans.push(ply_span(
                history.get(black_ply),
                black_ply,
                ply_count,
                theme,
            ));

            Line::from(spans).render(
                Rect {
                    x: inner.left(),
                    y: inner.top() + screen_row as u16,
                    width: inner.width,
                    height: 1,
                },
                buf,
            );
        }
    }
}

fn ply_span(
    ply: Option<&String>,
    index: usize,
    ply_count: usize,
    theme: &UiPalette,
) -> Span<'static> {
    let Some(san) = ply else {
        return Span::raw(" ".repeat(MOVE_COL_WIDTH));
    };
    let mut text = san.clone();
    if text.chars().count() > MOVE_COL_WIDTH {
        text = text.chars().take(MOVE_COL_WIDTH).collect();
    } else {
        let pad = MOVE_COL_WIDTH - text.chars().count();
        text.push_str(&" ".repeat(pad));
    }
    let is_latest = ply_count > 0 && index + 1 == ply_count;
    let style = if is_latest {
        theme.style(Role::Highlight).add_modifier(Modifier::BOLD)
    } else if index % 2 == 0 {
        theme.style(Role::Fg)
    } else {
        theme.style(Role::Muted)
    };
    Span::styled(text, style)
}
