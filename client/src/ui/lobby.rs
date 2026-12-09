//! Lobby dashboard: centered master–detail layout with mutually exclusive
//! `LobbyMode` states. Render-only: never mutates `Model`.

use crate::model::{ConnStatus, LobbyItem, LobbyMode, Model};
use crate::ui::components::{card_block, meter_bar};
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget};

/// The six legend champions with ELO and one-word style tag.
#[allow(clippy::type_complexity)]
const LEGEND_ENTRIES: &[(&str, &str, i32, &str, &str, u8, u8, u8, u8)] = &[
    (
        "carlsen",
        "Magnus Carlsen",
        2850,
        "The Universal Grinder",
        "Tactics",
        9,
        8,
        9,
        7,
    ),
    (
        "tal",
        "Mikhail Tal",
        2790,
        "The Magician from Riga",
        "Tactics",
        10,
        5,
        10,
        4,
    ),
    (
        "karpov",
        "Anatoly Karpov",
        2780,
        "The Boa Constrictor",
        "Positional",
        6,
        10,
        6,
        9,
    ),
    (
        "fischer",
        "Bobby Fischer",
        2785,
        "Classical Precision",
        "Positional",
        8,
        9,
        7,
        8,
    ),
    (
        "anand",
        "Viswanathan Anand",
        2770,
        "The Lightning Kid",
        "Tactics",
        9,
        7,
        8,
        7,
    ),
    (
        "morphy",
        "Paul Morphy",
        2690,
        "The Pride of New Orleans",
        "Aggression",
        8,
        6,
        9,
        5,
    ),
];

const LORE: &[(&str, &str)] = &[
    (
        "Magnus Carlsen",
        "The world's highest-rated player. A universal grinder who squeezes wins from drawn positions.",
    ),
    (
        "Mikhail Tal",
        "The Magician from Riga. Sacrificial wizard who creates chaos on the board.",
    ),
    (
        "Anatoly Karpov",
        "The Boa Constrictor. Positional master who slowly suffocates the opponent.",
    ),
    (
        "Bobby Fischer",
        "Classical precision. Deep preparation and relentless endgame technique.",
    ),
    (
        "Viswanathan Anand",
        "The Lightning Kid. Extremely fast, sharp calculation and opening preparation.",
    ),
    (
        "Paul Morphy",
        "The Pride of New Orleans. 19th-century attacking genius with open-game flair.",
    ),
];

/// Render the lobby screen.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, tick: u64) {
    // Centered dashboard container: max 104x32, flex-centered.
    let dashboard_w = u16::min(104, area.width.saturating_sub(2));
    let dashboard_h = u16::min(32, area.height.saturating_sub(2));
    let dashboard = Rect {
        x: area.left() + (area.width.saturating_sub(dashboard_w)) / 2,
        y: area.top() + (area.height.saturating_sub(dashboard_h)) / 2,
        width: dashboard_w,
        height: dashboard_h,
    };

    // Clear the full canvas so no dead void bleeds through.
    Block::default()
        .style(theme.style(Role::Bg))
        .render(area, buf);

    let card = card_block(Some(" TERMCHESS "), true, theme);
    let inner = card.inner(dashboard);
    card.render(dashboard, buf);

    // Vertical: header (5), body (min), footer hints handled by status.rs.
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(0)])
        .split(inner);

    render_header(buf, chunks[0], model, theme);
    render_body(buf, chunks[1], model, theme, tick);

    // Quit confirm overlay.
    if model.lobby.show_quit_confirm {
        render_confirm(buf, dashboard, theme);
    }
    if model.lobby.show_help || model.show_help {
        super::help::HelpOverlay::render(buf, area, theme);
    }
}

/// Top header bar: wordmark + profile/status pill.
fn render_header(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // Left: TERMCHESS wordmark.
    let wordmark = vec![
        Line::from(Span::styled(
            "TERMCHESS",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "terminal chess client",
            theme.style(Role::Muted),
        )),
        Line::from(""),
    ];
    Paragraph::new(wordmark).render(chunks[0], buf);

    // Right: profile & status pill.
    let username = model
        .user
        .as_ref()
        .map(|u| u.username.as_str())
        .unwrap_or("guest");
    let rating = model.lobby.rating;
    let pill_lines = vec![
        Line::from(vec![
            Span::styled(username, theme.style(Role::Fg).add_modifier(Modifier::BOLD)),
            profile_subtitle(model, rating, theme),
        ]),
        conn_status_line(model, theme),
    ];
    let pill = Paragraph::new(pill_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(ratatui::widgets::BorderType::Rounded)
                .border_style(theme.style(Role::Border)),
        )
        .alignment(Alignment::Right);
    pill.render(chunks[1], buf);
}

/// Line-1 profile subtitle: `· ELO <rating>` when online, muted `OFFLINE
/// PRACTICE` when offline. Never prints `· ELO 0` for an offline player.
fn profile_subtitle(model: &Model, _rating: i32, theme: &UiPalette) -> Span<'static> {
    match &model.conn {
        ConnStatus::Online { rating, .. } => {
            Span::styled(format!("  · ELO {rating}"), theme.style(Role::Muted))
        }
        _ => Span::styled("  OFFLINE PRACTICE", theme.style(Role::Muted)),
    }
}

/// Single honest connection badge (line 2 of the profile pill).
fn conn_status_line(model: &Model, theme: &UiPalette) -> Line<'static> {
    let (text, style) = match &model.conn {
        ConnStatus::Online { username, .. } => (
            format!("● Online  {username}"),
            theme.style(Role::Success),
        ),
        ConnStatus::Reconnecting {
            attempt: _,
            retry_in_s,
        } => (
            format!("◌ Reconnecting ({retry_in_s}s)"),
            theme.style(Role::Warn),
        ),
        ConnStatus::Offline => ("○ Offline Mode".to_string(), theme.style(Role::Muted)),
        ConnStatus::Connecting => ("  connecting...  ".to_string(), theme.style(Role::Warn)),
        ConnStatus::Disconnected => ("  ○ disconnected  ".to_string(), theme.style(Role::Muted)),
    };
    Line::from(Span::styled(text, style))
}

/// Main body: left menu + right inspector. In `LegendSelect` mode the body
/// becomes a master–detail split: left = legends list, right = dossier.
fn render_body(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, tick: u64) {
    if matches!(model.lobby.mode, LobbyMode::LegendSelect { .. }) {
        // Breadcrumb spans the full dashboard width.
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0)])
            .split(area);
        render_legend_breadcrumb(buf, chunks[0], theme);
        let body_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
            .split(chunks[1]);
        let list_block = card_block(Some(" legends "), true, theme);
        let list_inner = list_block.inner(body_chunks[0]);
        list_block.render(body_chunks[0], buf);
        render_legends_list(buf, list_inner, model, theme);
        let dossier_block = card_block(Some(" dossier "), true, theme);
        let dossier_inner = dossier_block.inner(body_chunks[1]);
        dossier_block.render(body_chunks[1], buf);
        render_legend_dossier_panel(buf, dossier_inner, model, theme);
        return;
    }
    let wide = area.width >= 96;
    let (menu_w, inspector_w) = if wide {
        (Constraint::Percentage(44), Constraint::Percentage(56))
    } else {
        (Constraint::Percentage(100), Constraint::Percentage(0))
    };
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([menu_w, inspector_w])
        .split(area);

    render_menu(buf, chunks[0], model, theme, tick);
    if wide {
        render_inspector(buf, chunks[1], model, theme, tick);
    } else {
        // Narrow: stack inspector below menu.
        let narrow = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(12), Constraint::Min(0)])
            .split(chunks[0]);
        render_menu(buf, narrow[0], model, theme, tick);
        render_inspector(buf, narrow[1], model, theme, tick);
    }
}

/// Left menu panel — 4 items.
fn render_menu(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, tick: u64) {
    let focused = matches!(model.lobby.mode, LobbyMode::Browse);
    let block = card_block(Some(" play "), focused, theme);
    let inner = block.inner(area);
    block.render(area, buf);

    let online_only = matches!(
        model.conn,
        ConnStatus::Disconnected | ConnStatus::Reconnecting { .. } | ConnStatus::Offline
    );

    let mut lines: Vec<Line> = Vec::with_capacity(8);

    for item in LobbyItem::ALL {
        let selected = model.lobby.selected == item;
        let disabled = online_only
            && matches!(
                item,
                LobbyItem::QuickMatch | LobbyItem::CreateFriendRoom | LobbyItem::JoinFriendRoom
            );

        let prefix = if selected { "▸ " } else { "  " };
        let (title, subtitle, tag) = match item {
            LobbyItem::QuickMatch => {
                let tc = model.lobby.time_control();
                let mins = tc.initial_ms / 60_000;
                let inc = tc.increment_ms / 1000;
                let rated = if model.lobby.rated { "Rated" } else { "Casual" };
                let state = match model.lobby.mode {
                    LobbyMode::SearchingQuickMatch { elapsed_s } => {
                        let spinner = super::widgets::GlyphSet::Unicode.spinner(tick);
                        format!(" {spinner} Searching… {elapsed_s}s")
                    }
                    _ => " idle".to_string(),
                };
                (
                    format!("{prefix}Quick Match"),
                    format!("  {mins}m+{inc}s · {rated} · Online matchmaking{state}"),
                    if disabled { " [requires server]" } else { "" },
                )
            }
            LobbyItem::PlayVsLegend => (
                format!("{prefix}Play vs Legend"),
                "  6 historical grandmaster styles · Offline ready".to_string(),
                "",
            ),
            LobbyItem::CreateFriendRoom => (
                format!("{prefix}Create Friend Room"),
                "  Generate a 6-char private invite code".to_string(),
                if disabled { " [requires server]" } else { "" },
            ),
            LobbyItem::JoinFriendRoom => (
                format!("{prefix}Join Friend Room"),
                "  Enter a friend's room code".to_string(),
                if disabled { " [requires server]" } else { "" },
            ),
        };

        let row_style = if selected {
            theme.style(Role::Fg).bg(theme.bg_highlight)
        } else if disabled {
            theme.style(Role::Muted)
        } else {
            theme.style(Role::Fg)
        };

        let mut title_spans: Vec<Span> = vec![Span::styled(title, row_style)];
        if !tag.is_empty() {
            title_spans.push(Span::styled(tag, theme.style(Role::Muted)));
        }
        lines.push(Line::from(title_spans));

        // Subtitle row.
        if !subtitle.is_empty() {
            let sub_line = Line::from(Span::styled(subtitle, theme.style(Role::Secondary)));
            lines.push(sub_line);
        }

        // Breathing row.
        lines.push(Line::from(""));
    }

    let paragraph = Paragraph::new(lines);
    paragraph.render(inner, buf);
}

/// Right inspector panel — dynamic contextual content.
fn render_inspector(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, tick: u64) {
    let block = card_block(Some(" inspector "), true, theme);
    let inner = block.inner(area);
    block.render(area, buf);

    match &model.lobby.mode {
        LobbyMode::Browse => {
            render_inspector_for_item(buf, inner, model.lobby.selected, model, theme, tick);
        }
        LobbyMode::SearchingQuickMatch { .. } => {
            render_inspector_for_item(buf, inner, LobbyItem::QuickMatch, model, theme, tick);
        }
        LobbyMode::LegendSelect { .. } => {
            // Handled by render_body master–detail split.
        }
        LobbyMode::FriendRoomHost { code } => {
            render_friend_host(buf, inner, code, theme);
        }
        LobbyMode::FriendRoomJoin { input, error } => {
            render_friend_join(buf, inner, input, error.as_deref(), theme);
        }
    }
}

/// Inspector content for a highlighted menu item.
fn render_inspector_for_item(
    buf: &mut Buffer,
    area: Rect,
    item: LobbyItem,
    model: &Model,
    theme: &UiPalette,
    tick: u64,
) {
    match item {
        LobbyItem::QuickMatch => {
            render_time_controls(buf, area, model, theme);
            if matches!(model.lobby.mode, LobbyMode::SearchingQuickMatch { .. }) {
                render_searching(buf, area, model, theme, tick);
            }
        }
        LobbyItem::PlayVsLegend => {
            render_legend_preview(buf, area, theme);
        }
        LobbyItem::CreateFriendRoom => {
            render_create_hint(buf, area, theme);
        }
        LobbyItem::JoinFriendRoom => {
            render_join_hint(buf, area, theme);
        }
    }
}

/// Quick Match: time control selector + rated toggle.
fn render_time_controls(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let tcs = ["1+0", "3+0", "5+0", "10+0"];
    let idx = model.lobby.time_control_idx;
    let mut items: Vec<(&str, &str)> = Vec::new();
    for (i, tc) in tcs.iter().enumerate() {
        let label = if i == idx { "selected" } else { "" };
        items.push((tc, label));
    }
    // Build a single line of pills.
    let mut spans: Vec<Span> = vec![Span::styled("Time control  ", theme.style(Role::Secondary))];
    for (i, tc) in tcs.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", theme.style(Role::Muted)));
        }
        let active = i == idx;
        spans.push(Span::styled(
            format!("[ {tc} ]"),
            if active {
                theme.style(Role::Accent).add_modifier(Modifier::BOLD)
            } else {
                theme.style(Role::Secondary)
            },
        ));
    }
    let line = Line::from(spans);
    let rect = Rect {
        x: area.left(),
        y: area.top(),
        width: area.width.min(line.width() as u16),
        height: 1,
    };
    line.render(rect, buf);

    // Rated / Casual toggle.
    let rated = model.lobby.rated;
    let toggle = Line::from(vec![
        Span::styled("Rated/Casual  ", theme.style(Role::Secondary)),
        Span::styled(
            if rated { "[ Rated ]" } else { "[ Casual ]" },
            if rated {
                theme.style(Role::Success).add_modifier(Modifier::BOLD)
            } else {
                theme.style(Role::Secondary)
            },
        ),
        Span::styled("  (r)", theme.style(Role::Muted)),
    ]);
    let rect = Rect {
        x: area.left(),
        y: area.top() + 1,
        width: area.width.min(toggle.width() as u16),
        height: 1,
    };
    toggle.render(rect, buf);
}

/// Searching state: spinner + timer + cancel hint.
fn render_searching(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, tick: u64) {
    let elapsed = match model.lobby.mode {
        LobbyMode::SearchingQuickMatch { elapsed_s } => elapsed_s,
        _ => 0,
    };
    let spinner = super::widgets::GlyphSet::Unicode.spinner(tick);
    let line = Line::from(vec![
        Span::styled(
            format!("{spinner} Searching for opponent…  {elapsed:02}s"),
            theme.style(Role::Warn),
        ),
        Span::styled("  [Esc] Cancel Search", theme.style(Role::Muted)),
    ]);
    let rect = Rect {
        x: area.left(),
        y: area.top() + 3,
        width: area.width.min(line.width() as u16),
        height: 1,
    };
    line.render(rect, buf);
}

/// Legend preview table.
fn render_legend_preview(buf: &mut Buffer, area: Rect, theme: &UiPalette) {
    let mut y = area.top();
    let title = Line::from(Span::styled(
        "Grandmaster styles",
        theme.style(Role::Secondary),
    ));
    let title_rect = Rect {
        x: area.left(),
        y,
        width: area.width,
        height: 1,
    };
    title.render(title_rect, buf);
    y += 1;

    for (_, name, elo, tag, _, _, _, _, _) in LEGEND_ENTRIES {
        let line = Line::from(vec![
            Span::styled(format!("  {name}"), theme.style(Role::Fg)),
            Span::styled(format!("  {elo}"), theme.style(Role::Muted)),
            Span::styled(format!("  {tag}"), theme.style(Role::Secondary)),
        ]);
        let rect = Rect {
            x: area.left(),
            y,
            width: area.width,
            height: 1,
        };
        line.render(rect, buf);
        y += 1;
    }

    let cta = Line::from(Span::styled(
        "  Press Enter to choose opponent →",
        theme.style(Role::Accent).add_modifier(Modifier::BOLD),
    ));
    let rect = Rect {
        x: area.left(),
        y,
        width: area.width,
        height: 1,
    };
    cta.render(rect, buf);
}

/// Create friend room hint.
fn render_create_hint(buf: &mut Buffer, area: Rect, theme: &UiPalette) {
    let lines = [
        Line::from(Span::styled(
            "Create a private 6-char invite code for a friend.",
            theme.style(Role::Secondary),
        )),
        Line::from(Span::styled(
            "  Press Enter to open room   [Esc] Back",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        )),
    ];
    for (i, line) in lines.iter().enumerate() {
        let rect = Rect {
            x: area.left(),
            y: area.top() + i as u16,
            width: area.width,
            height: 1,
        };
        line.render(rect, buf);
    }
}

/// Join friend room hint.
fn render_join_hint(buf: &mut Buffer, area: Rect, theme: &UiPalette) {
    let lines = [
        Line::from(Span::styled(
            "Enter your friend's 6-char room code.",
            theme.style(Role::Secondary),
        )),
        Line::from(Span::styled(
            "  Press Enter to type code   [Esc] Back",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        )),
    ];
    for (i, line) in lines.iter().enumerate() {
        let rect = Rect {
            x: area.left(),
            y: area.top() + i as u16,
            width: area.width,
            height: 1,
        };
        line.render(rect, buf);
    }
}

/// Full-screen legend selector dossier (replaces body when LegendSelect).
/// Legend selector breadcrumb: `Lobby › Play vs Legend   [Esc] Back`.
fn render_legend_breadcrumb(buf: &mut Buffer, area: Rect, theme: &UiPalette) {
    let breadcrumb = Line::from(vec![
        Span::styled("Lobby › Play vs Legend", theme.style(Role::Secondary)),
        Span::styled("   [Esc] Back", theme.style(Role::Muted)),
    ]);
    let rect = Rect {
        x: area.left(),
        y: area.top(),
        width: area.width,
        height: 1,
    };
    breadcrumb.render(rect, buf);
}

/// Left panel of the legend selector: clean legend list with right-aligned ELO.
fn render_legends_list(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let idx = match model.lobby.mode {
        LobbyMode::LegendSelect { selected_idx, .. } => selected_idx,
        _ => 0,
    };
    let inner_w = area.width.saturating_sub(2) as usize;
    let half = inner_w / 2;
    let mut y = area.top();
    for (i, (_id, n, e, _t, _, _, _, _, _)) in LEGEND_ENTRIES.iter().enumerate() {
        let selected = i == idx;
        let prefix = if selected { "▸ " } else { "  " };
        let name_col = format!("{prefix}{n}");
        let elo_col = format!("{e}");
        let pad = half.saturating_sub(name_col.len() + elo_col.len() + 2);
        let line = if selected {
            Line::from(vec![
                Span::styled(
                    name_col,
                    theme.style(Role::Accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ".repeat(pad), theme.style(Role::Muted)),
                Span::styled(elo_col, theme.style(Role::Muted)),
            ])
        } else {
            Line::from(vec![
                Span::styled(name_col, theme.style(Role::Fg)),
                Span::styled(" ".repeat(pad), theme.style(Role::Muted)),
                Span::styled(elo_col, theme.style(Role::Muted)),
            ])
        };
        let rect = Rect {
            x: area.left(),
            y,
            width: area.width,
            height: 1,
        };
        line.render(rect, buf);
        y += 1;
    }
}

/// Right panel of the legend selector: selected legend dossier (no list).
fn render_legend_dossier_panel(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let idx = match model.lobby.mode {
        LobbyMode::LegendSelect { selected_idx, .. } => selected_idx,
        _ => 0,
    };
    let (_id, name, elo, tag, _, tactics, positional, aggression, endgame) =
        LEGEND_ENTRIES[idx % LEGEND_ENTRIES.len()];
    let (_lore_name, lore) = LORE[idx % LORE.len()];

    let y = area.top();
    let name_line = Line::from(Span::styled(
        name,
        theme.style(Role::Fg).add_modifier(Modifier::BOLD),
    ));
    let rect = Rect {
        x: area.left(),
        y,
        width: area.width,
        height: 1,
    };
    name_line.render(rect, buf);

    let tag_line = Line::from(Span::styled(tag, theme.style(Role::Secondary)));
    let rect = Rect {
        x: area.left(),
        y: y + 1,
        width: area.width,
        height: 1,
    };
    tag_line.render(rect, buf);

    let elo_line = Line::from(Span::styled(
        format!("ELO {elo}"),
        theme.style(Role::Accent).add_modifier(Modifier::BOLD),
    ));
    let rect = Rect {
        x: area.left(),
        y: y + 2,
        width: area.width,
        height: 1,
    };
    elo_line.render(rect, buf);

    let lore_y = y + 4;
    for (i, ln) in wrap_text(lore, area.width as usize)
        .iter()
        .enumerate()
        .take(2)
    {
        let rect = Rect {
            x: area.left(),
            y: lore_y + i as u16,
            width: area.width,
            height: 1,
        };
        Line::from(Span::styled(ln, theme.style(Role::Secondary))).render(rect, buf);
    }

    // Skill meters.
    let meter_y = lore_y + 2;
    let meters = [
        ("Tactics", tactics),
        ("Positional", positional),
        ("Aggression", aggression),
        ("Endgame", endgame),
    ];
    for (i, (label, val)) in meters.iter().enumerate() {
        let bar = meter_bar(*val, 10, 10, theme);
        let line = Line::from(vec![
            Span::styled(format!("{label:<11}"), theme.style(Role::Fg)),
            Span::styled(" ", theme.style(Role::Muted)),
            bar,
        ]);
        let rect = Rect {
            x: area.left(),
            y: meter_y + i as u16,
            width: area.width,
            height: 1,
        };
        line.render(rect, buf);
    }

    // Side selector + CTA.
    let side_y = meter_y + meters.len() as u16 + 1;
    let side = Line::from(vec![
        Span::styled("Play as:  ", theme.style(Role::Secondary)),
        Span::styled("[ White ]", theme.style(Role::Fg)),
        Span::styled("  [ Random ]", theme.style(Role::Fg)),
        Span::styled("  [ Black ]", theme.style(Role::Fg)),
        Span::styled("  (←/→)", theme.style(Role::Muted)),
    ]);
    let rect = Rect {
        x: area.left(),
        y: side_y,
        width: area.width,
        height: 1,
    };
    side.render(rect, buf);

    let cta_y = side_y + 1;
    let cta = Line::from(Span::styled(
        "  [ Enter ] Start Match",
        theme.style(Role::Accent).add_modifier(Modifier::BOLD),
    ));
    let rect = Rect {
        x: area.left(),
        y: cta_y,
        width: area.width,
        height: 1,
    };
    cta.render(rect, buf);
}

/// Friend room host: spaced room code box.
fn render_friend_host(buf: &mut Buffer, area: Rect, code: &str, theme: &UiPalette) {
    let spaced: String = code.chars().flat_map(|c| [' ', c, ' ']).collect();
    let box_w = u16::min(30, spaced.len() as u16 + 4);
    let box_x = area.left() + (area.width.saturating_sub(box_w)) / 2;
    let box_y = area.top() + (area.height.saturating_sub(6)) / 2;

    let inner = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .style(theme.style(Role::Surface));
    let inner_rect = inner.inner(Rect {
        x: box_x,
        y: box_y,
        width: box_w,
        height: 6,
    });
    inner.render(
        Rect {
            x: box_x,
            y: box_y,
            width: box_w,
            height: 6,
        },
        buf,
    );

    let code_line = Line::from(Span::styled(
        spaced,
        theme.style(Role::Accent).add_modifier(Modifier::BOLD),
    ));
    let rect = Rect {
        x: inner_rect.left(),
        y: inner_rect.top() + 2,
        width: inner_rect.width,
        height: 1,
    };
    code_line.render(rect, buf);

    let status = Line::from(Span::styled(
        "◌ Waiting for opponent to join…",
        theme.style(Role::Warn),
    ));
    let rect = Rect {
        x: inner_rect.left(),
        y: inner_rect.top() + 3,
        width: inner_rect.width,
        height: 1,
    };
    status.render(rect, buf);

    let hint = Line::from(Span::styled("  [Esc] Close Room", theme.style(Role::Muted)));
    let rect = Rect {
        x: inner_rect.left(),
        y: inner_rect.top() + 4,
        width: inner_rect.width,
        height: 1,
    };
    hint.render(rect, buf);
}

/// Friend room join: framed input with 6 char slots.
fn render_friend_join(
    buf: &mut Buffer,
    area: Rect,
    input: &str,
    error: Option<&str>,
    theme: &UiPalette,
) {
    let slots: Vec<String> = (0..6)
        .map(|i| {
            if i < input.len() {
                input.chars().nth(i).unwrap().to_string()
            } else {
                " ".to_string()
            }
        })
        .collect();

    let frame_w = u16::min(34, area.width.saturating_sub(4));
    let frame_x = area.left() + (area.width.saturating_sub(frame_w)) / 2;
    let frame_y = area.top() + (area.height.saturating_sub(8)) / 2;

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .style(theme.style(Role::Surface));
    let inner = block.inner(Rect {
        x: frame_x,
        y: frame_y,
        width: frame_w,
        height: 8,
    });
    block.render(
        Rect {
            x: frame_x,
            y: frame_y,
            width: frame_w,
            height: 8,
        },
        buf,
    );

    // Render the 6 slots centered.
    let total_slot_w = slots.len() as u16 * 3;
    let slot_x = inner.left() + (inner.width.saturating_sub(total_slot_w)) / 2;
    for (i, s) in slots.iter().enumerate() {
        let sx = slot_x + i as u16 * 3;
        let cell = Line::from(Span::styled(
            format!(" {s} "),
            if i < input.len() {
                theme.style(Role::Fg).add_modifier(Modifier::BOLD)
            } else {
                theme.style(Role::Muted)
            },
        ));
        let rect = Rect {
            x: sx,
            y: inner.top() + 2,
            width: 3,
            height: 1,
        };
        cell.render(rect, buf);
    }

    let hint = Line::from(Span::styled(
        "  [Enter] Join   [Esc] Cancel",
        theme.style(Role::Muted),
    ));
    let rect = Rect {
        x: inner.left(),
        y: inner.top() + 4,
        width: inner.width,
        height: 1,
    };
    hint.render(rect, buf);

    if let Some(err) = error {
        let err_line = Line::from(Span::styled(format!(" {err} "), theme.style(Role::Error)));
        let rect = Rect {
            x: inner.left(),
            y: inner.top() + 5,
            width: inner.width,
            height: 1,
        };
        err_line.render(rect, buf);
    }
}

fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            if line.is_empty() {
                line = word.to_string();
            } else if line.len() + 1 + word.len() <= width {
                line.push(' ');
                line.push_str(word);
            } else {
                lines.push(line);
                line = word.to_string();
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn render_confirm(buf: &mut Buffer, area: Rect, theme: &UiPalette) {
    let w = u16::min(32, area.width.saturating_sub(2));
    let x = area.left() + (area.width.saturating_sub(w)) / 2;
    let y = area.top() + area.height / 3;
    let rect = Rect {
        x,
        y,
        width: w,
        height: 6,
    };
    let inner = crate::ui::widgets::frame(buf, rect, Some("quit?"), theme.style(Role::Warn));
    let text = [
        Line::from(""),
        Line::from(Span::styled("quit?", theme.style(Role::Fg))),
        Line::from(""),
        Line::from(Span::styled("  y = yes   n = no", theme.style(Role::Muted))),
    ];
    let height = inner.height as usize;
    for (i, line) in text.iter().enumerate() {
        if i >= height {
            break;
        }
        let rect = Rect {
            x: inner.left(),
            y: inner.top() + i as u16,
            width: inner.width,
            height: 1,
        };
        line.clone().render(rect, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColorChoice, Config};
    use crate::model::{Model, PlayColor, Screen};
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn test_model() -> Model {
        let mut model = Model::new(Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: "alice".into(),
            url_source: crate::config::UrlSource::Default,
            ascii: false,
            color: ColorChoice::Never,
            piece_style: crate::config::PieceStyle::Pixel,
            version: "0.1.0".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            no_splash: false,
            engine: None,
        });
        model.screen = Screen::Lobby;
        model.lobby.rating = 1200;
        model.user = Some(crate::protocol::User {
            user_id: "u1".into(),
            username: "alice".into(),
            rating: 1200,
            games_played: 10,
            wins: 5,
            losses: 3,
            draws: 2,
            is_bot: false,
            legend_id: String::new(),
            style_tag: String::new(),
        });
        model
    }

    fn render_buf(model: &Model, w: u16, h: u16) -> Buffer {
        let rect = Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
        let mut buf = Buffer::empty(rect);
        let theme = UiPalette::mono();
        render(&mut buf, rect, model, &theme, 0);
        buf
    }

    fn buf_text(buf: &Buffer) -> String {
        let area = buf.area();
        (0..area.height)
            .flat_map(|y| {
                let bc = buf.clone();
                (0..area.width).map(move |x| bc[(x, y)].symbol().to_string())
            })
            .collect()
    }

    #[test]
    fn lobby_no_contradictory_status_offline() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(
            !text.contains("● online"),
            "offline must not show ● online: {text}"
        );
        assert!(
            text.contains("○ Offline Mode") || text.contains("Offline"),
            "offline must show offline badge: {text}"
        );
    }

    #[test]
    fn lobby_no_truncated_words() {
        let model = test_model();
        for (w, h) in [(120, 40), (80, 24), (100, 32)] {
            let buf = render_buf(&model, w, h);
            let text = buf_text(&buf);
            assert!(
                !text.contains("offlin"),
                "clipped offlin at {w}x{h}: {text}"
            );
        }
    }

    #[test]
    fn lobby_menu_items_present() {
        let model = test_model();
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        for label in [
            "Quick Match",
            "Play vs Legend",
            "Create Friend Room",
            "Join Friend Room",
        ] {
            assert!(text.contains(label), "missing {label}: {text}");
        }
    }

    #[test]
    fn lobby_legend_dossier_shows_lore() {
        let mut model = test_model();
        model.lobby.mode = LobbyMode::LegendSelect {
            selected_idx: 1,
            play_as: PlayColor::White,
        };
        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(
            text.contains("The Magician from Riga"),
            "lore missing: {text}"
        );
        assert!(
            text.contains("[ Enter ] Start Match"),
            "CTA missing: {text}"
        );
    }

    #[test]
    fn lobby_compact_80x24_renders() {
        let model = test_model();
        let buf = render_buf(&model, 80, 24);
        let text = buf_text(&buf);
        assert!(text.contains("Quick Match"), "compact missing menu: {text}");
    }

    #[test]
    fn lobby_mutually_exclusive_modes_clear_state() {
        use crate::message::{LobbyMsg, Msg};
        use crate::update::update;

        let mut model = test_model();
        // Browse → searching quick match.
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::QueueJoin));
        assert!(
            matches!(model.lobby.mode, LobbyMode::SearchingQuickMatch { .. }),
            "expected SearchingQuickMatch"
        );
        // → friend room join.
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::EnterFriendRoomJoin));
        assert!(
            matches!(model.lobby.mode, LobbyMode::FriendRoomJoin { .. }),
            "expected FriendRoomJoin"
        );
        // → Esc returns to Browse, clearing prior modes.
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::CancelToBrowse));
        assert!(matches!(model.lobby.mode, LobbyMode::Browse));
        assert!(model.lobby.queue_start.is_none());

        let buf = render_buf(&model, 120, 40);
        let text = buf_text(&buf);
        assert!(
            !text.contains("Searching"),
            "searching leftover after Esc: {text}"
        );
        assert!(
            !text.contains("Waiting for opponent"),
            "host leftover after Esc: {text}"
        );
        assert!(
            text.contains("Quick Match"),
            "menu missing after Esc: {text}"
        );
    }

    #[test]
    fn lobby_join_code_uppercase_and_submits() {
        use crate::message::{LobbyMsg, Msg};
        use crate::protocol::ClientMsg;
        use crate::update::update;

        let mut model = test_model();
        model.lobby.selected = crate::model::LobbyItem::JoinFriendRoom;
        // Open join input.
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::EnterFriendRoomJoin));
        // Type "328g7m" → uppercased to "328G7M".
        for c in "328g7m".chars() {
            let ev = crossterm::event::Event::Key(crossterm::event::KeyEvent {
                code: crossterm::event::KeyCode::Char(c),
                modifiers: crossterm::event::KeyModifiers::NONE,
                kind: crossterm::event::KeyEventKind::Press,
                state: crossterm::event::KeyEventState::NONE,
            });
            let _ = update(&mut model, Msg::Input(ev));
        }
        assert!(
            matches!(
                model.lobby.mode,
                LobbyMode::FriendRoomJoin { ref input, .. } if input == "328G7M"
            ),
            "join code not uppercased: {:?}",
            model.lobby.mode
        );
        // The joined code is uppercased to "328G7M" (asserted above via model state).

        // Enter submits JoinFriendRoom { code: "328G7M" }.
        let submit = crossterm::event::Event::Key(crossterm::event::KeyEvent {
            code: crossterm::event::KeyCode::Enter,
            modifiers: crossterm::event::KeyModifiers::NONE,
            kind: crossterm::event::KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        });
        let cmd = update(&mut model, Msg::Input(submit));
        match cmd {
            Some(crate::command::Cmd::Send(ClientMsg::JoinFriendRoom(
                crate::protocol::JoinFriendRoom { code },
            ))) => assert_eq!(code, "328G7M"),
            other => panic!("expected JoinFriendRoom command, got {other:?}"),
        }
    }
}
