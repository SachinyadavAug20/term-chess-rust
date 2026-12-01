//! Status bar widget (connection state, rating, clock).

use crate::model::{ConnState, Model};
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{frame, GlyphSet};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the status bar at the bottom of the screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme, tick: u64) {
    let inner = frame(buf, area, Some("status"), theme.style(Role::Accent));
    let mut lines = Vec::new();

    let conn_text = match model.conn {
        ConnState::Connected => format!("{} connected", GlyphSet::Unicode.check()),
        ConnState::Connecting => " connecting..".to_string(),
        ConnState::Reconnecting {
            attempt,
            retry_in_ms,
        } => format!(
            " reconnecting #{attempt} in {}s  [r] retry",
            retry_in_ms / 1000
        ),
        ConnState::Disconnected => format!("{} disconnected", GlyphSet::Unicode.dot()),
    };
    lines.push(Line::from(Span::styled(
        conn_text,
        theme.style(match model.conn {
            ConnState::Connected => Role::Success,
            ConnState::Connecting => Role::Warn,
            ConnState::Reconnecting { .. } => Role::Warn,
            ConnState::Disconnected => Role::Error,
        }),
    )));

    if let Some(u) = &model.user {
        lines.push(Line::from(Span::styled(
            format!(" {} | {} | {}", u.username, u.rating, model.lobby.wld()),
            theme.style(Role::Fg),
        )));
    }

    let spinner = GlyphSet::Unicode.spinner(tick);
    lines.push(Line::from(Span::styled(
        format!(" {spinner}  q:quit  h:help"),
        theme.style(Role::Muted),
    )));

    let text: ratatui::text::Text = lines.into_iter().collect();
    Paragraph::new(text).render(inner, buf);
}
