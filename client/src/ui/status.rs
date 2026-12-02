//! Status bar widget: Neovim-style mode line + connection state + key hints.
//! Two lines: mode/connection/user on line 0, keybindings on line 1.
//! Render-only: never mutates `Model`.

use crate::model::{ConnState, Mode, Model};
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{frame, GlyphSet};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the status bar at the bottom of the screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme, tick: u64) {
    let inner = frame(buf, area, Some("status"), theme.style(Role::Accent));

    // Mode indicator.
    let mode_str = match model.mode {
        Mode::Normal => " NORMAL ",
        Mode::Insert => " INSERT ",
        Mode::Command => " COMMAND ",
    };
    let mode_role = match model.mode {
        Mode::Normal => Role::Success,
        Mode::Insert => Role::Warn,
        Mode::Command => Role::Accent,
    };

    // Connection state.
    let conn_text = match model.conn {
        ConnState::Connected => format!("{} connected", GlyphSet::Unicode.check()),
        ConnState::Connecting => " connecting..".to_string(),
        ConnState::Reconnecting {
            attempt,
            retry_in_ms,
        } => format!(" reconnecting #{attempt} in {}s", retry_in_ms / 1000),
        ConnState::Disconnected => format!("{} disconnected", GlyphSet::Unicode.dot()),
    };
    let conn_role = match model.conn {
        ConnState::Connected => Role::Success,
        ConnState::Connecting => Role::Warn,
        ConnState::Reconnecting { .. } => Role::Warn,
        ConnState::Disconnected => Role::Error,
    };

    // User + rating.
    let user_info = model
        .user
        .as_ref()
        .map(|u| format!(" {} | {} | {}", u.username, u.rating, model.lobby.wld()))
        .unwrap_or_default();

    // Mode-specific key hints.
    let hints = match model.screen {
        crate::model::Screen::Connect => " Enter connect · q quit · ? help",
        crate::model::Screen::Lobby => {
            if model.lobby.join_input {
                " Enter join · Esc cancel · ? help"
            } else {
                " j/k move · h/l TC · r rated · Enter select · c room · / join · ? help · q quit"
            }
        }
        crate::model::Screen::Match => {
            if matches!(model.conn, ConnState::Reconnecting { .. }) {
                "[r] retry now · hjkl move · Enter move · i algebraic · Tab chat · f flip · : cmd · ? help · q resign"
            } else {
                " hjkl move · Enter move · i algebraic · Tab chat · f flip · : cmd · ? help · q resign"
            }
        }
    };

    let spinner = GlyphSet::Unicode.spinner(tick);
    let lines: Vec<Line> = vec![
        Line::from(vec![
            Span::styled(mode_str, theme.style(mode_role)),
            Span::styled("  ", theme.style(Role::Muted)),
            Span::styled(conn_text, theme.style(conn_role)),
            Span::styled(user_info, theme.style(Role::Fg)),
        ]),
        Line::from(vec![
            Span::styled(hints, theme.style(Role::Muted)),
            Span::styled(format!(" {spinner}  Ctrl+C quit"), theme.style(Role::Muted)),
        ]),
    ];
    let text: ratatui::text::Text = lines.into_iter().collect();
    Paragraph::new(text).render(inner, buf);
}
