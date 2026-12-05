//! Status bar widget: single-line footer with per-screen key hints and connection state.
//! Render-only: never mutates `Model`.

use crate::model::{ConnState, Model, Screen};
use crate::ui::theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the status bar at the bottom of the screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme, _tick: u64) {
    // Connection state prefix.
    let conn_prefix = if model.config.offline {
        " ● offline  ".to_string()
    } else {
        match model.conn {
            ConnState::Connected => " ● online  ".to_string(),
            ConnState::Connecting => "  connecting...  ".to_string(),
            ConnState::Reconnecting {
                attempt,
                retry_in_ms,
            } => {
                format!(" reconnecting #{attempt} in {}s  ", retry_in_ms / 1000)
            }
            ConnState::Disconnected => "  ○ disconnected  ".to_string(),
        }
    };

    let hints = match model.screen {
        Screen::Connect => " Enter connect · q quit · ? help",
        Screen::Lobby => {
            if model.lobby.join_input {
                " Enter join · Esc cancel · ? help"
            } else {
                " j/k or ↑↓ move · Enter select · ? help · q quit"
            }
        }
        Screen::Match => " P/N/B/R/Q/K piece · a-h/1-8 square · arrows/Enter move · Tab target · v style · Ctrl+R resign · ? help",
    };

    let line = Line::from(vec![
        Span::styled(conn_prefix, theme.style(Role::Muted)),
        Span::styled(hints, theme.style(Role::Muted)),
        Span::styled("  Ctrl+C quit", theme.style(Role::Muted)),
    ]);
    Paragraph::new(line).render(area, buf);
}
