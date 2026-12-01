//! Top-level view: dispatches to screen widgets. Render-only.

use crate::model::{Model, Screen};
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{apply_theme, frame};
use crate::ui::{board, chat, help, history, lobby, status};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the full frame for `model` into `buf`.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, tick: u64) {
    let theme = apply_theme(model.config.color, model.config.ascii);

    // Background.
    let bg = ratatui::widgets::Block::default().style(theme.style(Role::Bg));
    bg.render(area, buf);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(area);

    match model.screen {
        Screen::Connect => render_connect(buf, chunks[0], model, &theme),
        Screen::Lobby => lobby::render(buf, chunks[0], model, &theme, tick),
        Screen::Match => {
            let bchunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
                .split(chunks[0]);
            board::BoardWidget::render(buf, bchunks[0], model, &theme);
            let right_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(bchunks[1]);
            history::HistoryWidget::render(buf, right_chunks[0], model, &theme);
            chat::ChatWidget::render(
                buf,
                right_chunks[1],
                model,
                &theme,
                matches!(model.board.focus, crate::model::FocusMode::Chat),
            );
        }
    }

    status::render(buf, chunks[1], model, &theme, tick);

    // Overlays (rendered full-screen over everything).
    if model.show_help {
        help::HelpOverlay::render(buf, area, &theme);
    }
    if model.error.is_some() {
        render_error(buf, area, model, &theme);
    }
}

fn render_connect(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
    let inner = frame(buf, area, Some("connect"), theme.style(Role::Accent));
    let url = &model.config.server_url;
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("server: {url}"),
            theme.style(Role::Fg),
        )),
        Line::from(Span::styled(
            format!("source: {}", model.config.url_source),
            theme.style(Role::Muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "press Enter to connect",
            theme.style(Role::Highlight),
        )),
        Line::from(Span::styled("q to quit", theme.style(Role::Muted))),
    ];
    Paragraph::new(lines).render(inner, buf);
}

fn render_error(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
    let text = model.error.as_deref().unwrap_or("");
    let width = area.width.max(20) as usize;
    let inner_w = width.saturating_sub(4);
    let x = area.left() + 2;
    let y = area.top() + area.height / 2;
    let lines: Vec<Line> = vec![
        Line::from(Span::styled("error", theme.style(Role::Error))),
        Line::from(Span::styled(text, theme.style(Role::Fg))),
    ];
    let paragraph = Paragraph::new(lines).block(
        ratatui::widgets::Block::default()
            .borders(ratatui::widgets::Borders::ALL)
            .border_style(theme.style(Role::Error)),
    );
    let rect = Rect {
        x,
        y,
        width: inner_w as u16,
        height: 4,
    };
    paragraph.render(rect, buf);
}
