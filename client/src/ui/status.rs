//! Status bar widget: one-line footer with keycap hints.
//! Render-only: never mutates `Model`.

use crate::model::{ConnStatus, Model, Screen};
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the status bar at the bottom of the screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, _tick: u64) {
    let line = match model.screen {
        Screen::Lobby => render_lobby_footer(model, theme, area.width),
        Screen::Match => render_match_footer(model, theme, area.width),
        Screen::Connect => render_connect_footer(model, theme),
    };
    Paragraph::new(line).render(area, buf);
}

/// Lobby footer hints — Helix/Lazygit-style keycaps (bold amber key, muted
/// label, 2-space gaps). Two variants so nothing is ever clipped mid-word:
/// full width at >= 92 cols, compact below. Both variants fit comfortably
/// inside 80 columns, guaranteeing zero clipping at 80×24, 88×36, 140×48.
fn render_lobby_footer(_model: &Model, theme: &UiPalette, width: u16) -> Line<'static> {
    let key = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let label = theme.style(Role::Muted);
    let gap = Span::styled("  ", label);
    let mut spans: Vec<Span> = vec![Span::styled("offline", label), Span::styled("  ", label)];
    let pairs: &[(&str, &str)] = if width >= 92 {
        &[
            ("j/k", "move"),
            ("1-6", "jump"),
            ("h/l", "side"),
            ("t", "clock"),
            ("v", "art"),
            ("Enter", "play"),
            ("?", "manual"),
            ("q", "quit"),
        ]
    } else {
        &[
            ("j/k", "move"),
            ("h/l", "side"),
            ("t", "clock"),
            ("Enter", "play"),
            ("?", "manual"),
            ("q", "quit"),
        ]
    };
    for &(k, l) in pairs {
        spans.push(Span::styled(k, key));
        spans.push(Span::styled(" ", label));
        spans.push(Span::styled(l, label));
        spans.push(gap.clone());
    }
    Line::from(spans)
}

/// Match footer — bold amber keys with muted gray labels.
///
/// Drops `[u] Undo` and `[f] Flip` gracefully when terminal width < 96 so
/// nothing ever truncates mid-bracket.
pub(crate) fn render_match_footer(model: &Model, theme: &UiPalette, width: u16) -> Line<'static> {
    let prefix = if model.config.offline {
        "offline  "
    } else {
        match &model.conn {
            ConnStatus::Online { .. } => "online  ",
            ConnStatus::Connecting | ConnStatus::Disconnected | ConnStatus::Offline => "offline  ",
        }
    };
    let key = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let label = theme.style(Role::Muted);
    let gap = Span::styled("  ", label);
    // (key, label) pairs in priority order — highest priority first.
    let pairs: &[(&str, &str)] = &[
        ("[Click/Arrows]", "Move"),
        ("[a-h/1-8]", "Square"),
        ("[u]", "Undo"),
        ("[v]", "Art"),
        ("[s]", "Skin"),
        ("[f]", "Flip"),
        ("[^R]", "Resign"),
        ("[?]", "Help"),
    ];
    let mut spans: Vec<Span> = vec![Span::styled(prefix, label)];
    let mut used = prefix.chars().count();
    for &(k, l) in pairs {
        // Drop [u] Undo and [f] Flip when terminal is narrow (< 96 cols).
        let seg_skip = matches!(k, "[u]" | "[f]") && width < 96;
        if seg_skip {
            continue;
        }
        let seg_len = k.chars().count() + 1 + l.chars().count() + 2;
        if used + seg_len > width as usize {
            break; // drop this and every lower-priority pair
        }
        spans.push(Span::styled(k, key));
        spans.push(Span::styled(" ", label));
        spans.push(Span::styled(l, label));
        spans.push(gap.clone());
        used += seg_len;
    }
    Line::from(spans)
}

/// Connect footer — offline-first, never dials a WebSocket.
fn render_connect_footer(_model: &Model, theme: &UiPalette) -> Line<'static> {
    let label = theme.style(Role::Muted);
    Line::from(Span::styled(
        "offline   [Enter] Play   [?] Help   [q] Quit",
        label,
    ))
}

/// Format a clock value (ms) as `MM:SS`.
pub(crate) fn format_clock(ms: i32) -> String {
    let total = ms.max(0) / 1000;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}
