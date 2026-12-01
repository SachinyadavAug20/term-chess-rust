//! Lobby screen widget: rating/W-L-D, quick match, friend room, queue.

use crate::model::Model;
use crate::ui::theme::{Role, Theme};
use crate::ui::widgets::{frame, wrap, GlyphSet};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the lobby screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme, tick: u64) {
    let lobby = &model.lobby;
    let inner = frame(buf, area, Some("lobby"), theme.style(Role::Accent));

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6),
            Constraint::Length(6),
            Constraint::Length(6),
            Constraint::Length(6),
            Constraint::Min(0),
        ])
        .split(inner);

    // Header: rating + W-L-D + live matches.
    let header = vec![
        Line::from(Span::styled(
            format!(
                " {}  {}",
                model
                    .user
                    .as_ref()
                    .map(|u| u.username.as_str())
                    .unwrap_or("guest"),
                lobby.wld()
            ),
            theme.style(Role::Fg),
        )),
        Line::from(Span::styled(
            format!("  live matches: {}", lobby.live_matches),
            theme.style(Role::Muted),
        )),
    ];
    Paragraph::new(header).render(chunks[0], buf);

    // Quick match row: time control + rated + queue state.
    let tc = lobby.time_control();
    let mins = tc.initial_ms / 60_000;
    let inc = tc.increment_ms / 1000;
    let mut queue_line = format!(
        "quick match: {mins}m+{inc}s  rated: {}  {}",
        if lobby.rated { "on" } else { "off" },
        if lobby.queued {
            format!("queueing {}s", lobby.queue_elapsed_ms / 1000)
        } else {
            "idle".to_string()
        }
    );
    if lobby.queued {
        queue_line.push_str(&format!("  {}", GlyphSet::Unicode.spinner(tick)));
    }
    Paragraph::new(Line::from(Span::styled(queue_line, theme.style(Role::Fg))))
        .render(chunks[1], buf);

    // Friend room.
    let fr_line = match &lobby.friend_room {
        Some(room) => format!("friend room: {}  share: {}", room.code, room.share_text),
        None => "friend room: none created".to_string(),
    };
    Paragraph::new(Line::from(Span::styled(fr_line, theme.style(Role::Fg)))).render(chunks[2], buf);

    // Join form + disconnected banner.
    let mut bottom: Vec<Line> = Vec::new();
    bottom.push(Line::from(Span::styled(
        format!("join code: {}", lobby.join_code),
        theme.style(Role::Fg),
    )));
    if lobby.disconnected {
        let mut banner = "disconnected".to_string();
        if let Some(ms) = lobby.retry_countdown_ms {
            banner.push_str(&format!(" retry in {}s", ms / 1000));
        }
        bottom.push(Line::from(Span::styled(banner, theme.style(Role::Error))));
    }
    for line in wrap(
        "Enter = connect / join   Tab = help   q = quit",
        inner.width as usize,
    ) {
        bottom.push(Line::from(Span::styled(line, theme.style(Role::Muted))));
    }
    Paragraph::new(bottom).render(chunks[4], buf);

    // Quit confirm overlay.
    if model.screen == crate::model::Screen::Lobby && lobby.show_quit_confirm {
        render_confirm(buf, inner, theme, "quit?", "y = yes  n = no");
    }

    // Help overlay.
    if lobby.show_help || model.show_help {
        super::help::HelpOverlay::render(buf, area, theme);
    }
}

fn render_confirm(buf: &mut Buffer, area: Rect, theme: &Theme, title: &str, hint: &str) {
    let inner = frame(buf, area, Some(title), theme.style(Role::Warn));
    let text = vec![
        Line::from(""),
        Line::from(Span::styled(hint, theme.style(Role::Fg))),
        Line::from(""),
    ];
    Paragraph::new(text).render(inner, buf);
}
