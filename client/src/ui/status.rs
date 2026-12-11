//! Status bar widget: one-line footer with keycap hints.
//! Render-only: never mutates `Model`.

use crate::model::{Model, Screen};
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
        Screen::OnlineLobby => render_online_lobby_footer(model, theme, area.width),
        Screen::OnlineMatch | Screen::Match => render_match_footer(model, theme, area.width),
        Screen::Connect => render_connect_footer(model, theme),
    };
    Paragraph::new(line).render(area, buf);
}

/// Online lobby footer hints.
fn render_online_lobby_footer(model: &Model, theme: &UiPalette, width: u16) -> Line<'static> {
    let key = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let label = theme.style(Role::Muted);
    let gap = Span::styled("  ", label);
    let status = model.online_lobby.status.clone();
    let mut spans: Vec<Span> = vec![Span::styled(status, label), Span::styled("  ", label)];
    let wide = width >= 96;
    let pairs: &[(&str, &str)] = if wide {
        &[
            ("1", "quick"),
            ("2", "create"),
            ("3", "join"),
            ("c", "chat"),
            ("q", "back"),
        ]
    } else {
        &[
            ("1", "quick"),
            ("2", "create"),
            ("3", "join"),
            ("q", "back"),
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

/// Lobby footer hints — Helix/Lazygit-style keycaps (bold amber key, muted
/// label, 2-space gaps). Wide terminals (>= 96 cols) show the full set
/// including `v art` and `g star`; narrow terminals drop both to guarantee
/// zero clipping at 80×24, 88×36, 140×48.
fn render_lobby_footer(_model: &Model, theme: &UiPalette, width: u16) -> Line<'static> {
    let key = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let label = theme.style(Role::Muted);
    let gap = Span::styled("  ", label);
    let mut spans: Vec<Span> = vec![Span::styled("offline", label), Span::styled("  ", label)];
    let wide = width >= 96;
    let pairs: &[(&str, &str)] = if wide {
        &[
            ("Enter", "play"),
            ("j/k", "move"),
            ("h/l", "side"),
            ("t", "clock"),
            ("v", "art"),
            ("?", "guide"),
            ("g", "star"),
            ("q", "quit"),
        ]
    } else {
        &[
            ("Enter", "play"),
            ("j/k", "move"),
            ("h/l", "side"),
            ("t", "clock"),
            ("?", "guide"),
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

/// Match footer — always `offline` in offline/local mode (never `online` or
/// `disconnected`). Bracket-free keycap typography matching the lobby:
/// bold amber key `#F59E0B` + muted gray label `#6B7280`, 2-space gaps.
///
/// During play (>= 104 cols): `offline   Space jump   x xray   u undo   v art   s
/// skin   f flip   ^R resign   ? manual   q quit`
/// During play (< 104 cols): drops `f flip` to guarantee zero clipping.
/// On game over: `offline   r again   m menu   v art   s skin   f flip   ? guide   q quit`.
///
/// Zero clipping at 80×24, 96×36, 140×48.
pub(crate) fn render_match_footer(model: &Model, theme: &UiPalette, width: u16) -> Line<'static> {
    // Offline/local mode always reads `offline`. Never `online` or
    // `disconnected` during an offline bot game.
    let prefix = Span::styled("offline", theme.style(Role::Muted));
    let key = theme.style(Role::Accent).add_modifier(Modifier::BOLD);
    let label = theme.style(Role::Muted);
    let gap = Span::styled("  ", label);
    let game_over = model.board.game_over.is_some();
    // (key, label) pairs in priority order — highest priority first.
    let pairs: &[(&str, &str)] = if game_over {
        &[
            ("r", "again"),
            ("m", "menu"),
            ("v", "art"),
            ("s", "skin"),
            ("f", "flip"),
            ("?", "guide"),
            ("q", "quit"),
        ]
    } else if width >= 104 {
        &[
            ("Space", "jump"),
            ("x", "xray"),
            ("u", "undo"),
            ("v", "art"),
            ("s", "skin"),
            ("f", "flip"),
            ("^R", "resign"),
            ("?", "manual"),
            ("q", "quit"),
        ]
    } else {
        &[
            ("Space", "jump"),
            ("x", "xray"),
            ("u", "undo"),
            ("v", "art"),
            ("s", "skin"),
            ("^R", "resign"),
            ("?", "manual"),
            ("q", "quit"),
        ]
    };
    let mut spans: Vec<Span> = vec![prefix, Span::styled("   ", label)];
    for &(k, l) in pairs {
        spans.push(Span::styled(k, key));
        spans.push(Span::styled(" ", label));
        spans.push(Span::styled(l, label));
        spans.push(gap.clone());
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
