//! Status bar widget: per-screen footer with connection pill and keycap hints.
//! Render-only: never mutates `Model`.

use crate::model::{ConnStatus, LobbyMode, Model, Screen};
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

/// Render the status bar at the bottom of the screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, _tick: u64) {
    let line = match model.screen {
        Screen::Connect => Line::from(vec![
            Span::styled(" ● connect  ", theme.style(Role::Muted)),
            Span::styled("Enter connect · q quit · ? help", theme.style(Role::Muted)),
        ]),
        Screen::Lobby => render_lobby_footer(model, theme),
        Screen::Match => render_match_footer(model, theme),
    };
    Paragraph::new(line).render(area, buf);
}

/// Connection badge — the single source of truth for every connection
/// indicator (header, body, footer). Never renders green `● online` while
/// reconnecting or offline.
fn conn_pill(model: &Model, theme: &UiPalette) -> Line<'static> {
    let (text, style) = match &model.conn {
        ConnStatus::Online { username, rating } => (
            format!("● Online  {username} · ELO {rating}"),
            theme.style(Role::Success),
        ),
        ConnStatus::Reconnecting {
            attempt: _,
            retry_in_s,
        } => (
            format!("◌ Reconnecting ({retry_in_s}s)"),
            theme.style(Role::Warn),
        ),
        ConnStatus::Offline => ("○ Offline Mode".to_string(), theme.style(Role::Error)),
        ConnStatus::Connecting => ("  connecting...  ".to_string(), theme.style(Role::Warn)),
        ConnStatus::Disconnected => ("  ○ disconnected  ".to_string(), theme.style(Role::Muted)),
    };
    Line::from(Span::styled(text, style))
}

/// Lobby footer hints, keyed to the active mutually-exclusive `LobbyMode`.
fn render_lobby_footer(model: &Model, theme: &UiPalette) -> Line<'static> {
    let hints = match &model.lobby.mode {
        LobbyMode::Browse => {
            "[↑↓] Navigate  [←→] Option  [Enter] Select  [1-4] Jump  [?] Help  [q] Quit"
        }
        LobbyMode::LegendSelect { .. } => {
            "[↑↓] Choose Legend  [←→] Color  [Enter] Start Match  [Esc] Back"
        }
        LobbyMode::FriendRoomJoin { .. } => {
            "[A-Z/0-9] Type Code  [Backspace] Delete  [Enter] Join  [Esc] Cancel"
        }
        LobbyMode::SearchingQuickMatch { .. } => "[Esc] Cancel Search  [?] Help  [q] Quit",
        LobbyMode::FriendRoomHost { .. } => "[Esc] Close Room  [?] Help  [q] Quit",
    };
    let mut spans: Vec<Span<'static>> = conn_pill(model, theme).into_iter().collect();
    spans.push(Span::styled("   ", theme.style(Role::Muted)));
    spans.push(Span::styled(hints, theme.style(Role::Secondary)));
    Line::from(spans)
}

/// Match footer — preserves the existing hint string so the match screen
/// keeps its established contract.
fn render_match_footer(model: &Model, theme: &UiPalette) -> Line<'static> {
    let hints =
        "click or arrows/Enter · a-h/1-8 · Tab target · v pieces · s skin · Ctrl+R resign · ? help";
    let prefix = match &model.conn {
        ConnStatus::Online { .. } => "● online  ",
        ConnStatus::Connecting => "  connecting...  ",
        ConnStatus::Reconnecting {
            attempt,
            retry_in_s,
        } => {
            return Line::from(vec![
                Span::styled(
                    format!(" reconnecting #{attempt} in {retry_in_s}s  "),
                    theme.style(Role::Warn),
                ),
                Span::styled(hints, theme.style(Role::Muted)),
            ]);
        }
        ConnStatus::Disconnected => "  ○ disconnected  ",
        ConnStatus::Offline => "● offline  ",
    };
    let prefix = if model.config.offline {
        "● offline  "
    } else {
        prefix
    };
    Line::from(vec![
        Span::styled(prefix, theme.style(Role::Muted)),
        Span::styled(hints, theme.style(Role::Muted)),
    ])
}
