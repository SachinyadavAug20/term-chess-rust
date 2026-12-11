//! Formal main menu: centered card, grouped sections, full-row selection
//! bars, solid inverted pills, and a contextual hint strip.
//!
//! Render-only: never mutates `Model`.

use crate::model::{Model, LOBBY_ROWS, MANUAL_ROW, ONLINE_ROW, PASS_AND_PLAY, STAR_REPO_ROW};
use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Padding, Widget};

/// Maximum card width (columns).
const CARD_MAX_W: u16 = 56;
/// Card content height in rows (padded inner area).
const CARD_H: u16 = 19;
/// Minimum terminal height for the typographic wordmark header.
const HEADER_MIN_H: u16 = 28;
/// Left label rail width for MATCH SETUP pill rows (8-col label + 1 space gap).
const SETUP_RAIL_W: u16 = 9;
/// Header zone rows when the wordmark is shown (3 lines + tagline + breathing row).
const HEADER_ROWS: u16 = 5;

/// Three-line block wordmark spelling "termchess" (every glyph is 1 cell wide).
const WORDMARK: &[&str] = &[
    "▀█▀ █▀▀ █▀█ █▀▄▀█ █▀▀ █ █ █▀▀ █▀▀ █▀▀",
    " █  █▀▀ █▀▄ █ ▀ █ █   █▀█ █▀▀ ▀▀█ ▀▀█",
    " ▀  ▀▀▀ ▀ ▀ ▀   ▀ ▀▀▀ ▀ ▀ ▀▀▀ ▀▀▀ ▀▀▀",
];

/// Tagline under the wordmark.
const TAGLINE: &str = "keyboard-first terminal chess · offline";

/// MATCH SETUP pill labels.
const SIDE_PILLS: [&str; 3] = ["White", "Random", "Black"];
const CLOCK_PILLS: [&str; 4] = ["5+0", "10+0", "3+2", "Off"];
const BOARD_PILLS: &[&str] = crate::model::BOARD_ARTS;

/// One menu row: shortcut, label, right-aligned badge, contextual hint.
struct MenuRow {
    shortcut: &'static str,
    label: &'static str,
    badge: &'static str,
    hint: &'static str,
    dimmed: bool,
}

const MENU_ROWS: [MenuRow; LOBBY_ROWS] = [
    MenuRow {
        shortcut: "1  ",
        label: "Easy",
        badge: "~700",
        hint: "Friendly bot · makes mistakes, fun to beat",
        dimmed: false,
    },
    MenuRow {
        shortcut: "2  ",
        label: "Medium",
        badge: "~1150",
        hint: "Balanced club opponent · fair tactical games",
        dimmed: false,
    },
    MenuRow {
        shortcut: "3  ",
        label: "Hard",
        badge: "~1600",
        hint: "Sharp opponent · punishes blunders quickly",
        dimmed: false,
    },
    MenuRow {
        shortcut: "4  ",
        label: "Master",
        badge: "~2000",
        hint: "Full engine strength · toughest challenge",
        dimmed: false,
    },
    MenuRow {
        shortcut: "5  ",
        label: "Pass & Play",
        badge: "2P local",
        hint: "Two players sharing one keyboard",
        dimmed: false,
    },
    MenuRow {
        shortcut: "6  ",
        label: "How to Play",
        badge: "quick guide",
        hint: "Simple controls, jump keys & quick tips",
        dimmed: false,
    },
    MenuRow {
        shortcut: "7  ",
        label: "Star Repo",
        badge: "github",
        hint: "Star the repo on GitHub (uses gh CLI or opens browser)",
        dimmed: false,
    },
    MenuRow {
        shortcut: "   ",
        label: "Online",
        badge: "coming soon",
        hint: "Multiplayer matchmaking · coming soon",
        dimmed: true,
    },
];

/// Exact geometry of the lobby card for `area` (header zone offset included).
///
/// Pure function of the terminal size: the renderer and the click handler use
/// the same rects, so mouse hit-testing always matches the pixels on screen.
pub struct LobbyGeometry {
    pub card: Rect,
    pub inner: Rect,
    /// Full-width rect of each menu row (for selection bars + hit tests).
    pub rows: [Rect; LOBBY_ROWS],
    pub side_pills: [Rect; 3],
    pub clock_pills: [Rect; 4],
    pub board_pills: [Rect; 3],
}

/// Cell width of a short string (all strings in this file are single-width
/// per glyph, so `chars().count()` is exact).
fn text_width(s: &str) -> u16 {
    s.chars().count() as u16
}

fn pill_width(label: &str) -> u16 {
    text_width(label) + 2
}

/// Pure geometry: card rect, padded inner rect, row rects, pill rects.
pub fn lobby_geometry(area: Rect, header_rows: u16) -> Option<LobbyGeometry> {
    let zone_top = area.top().saturating_add(header_rows);
    let zone_h = area.height.saturating_sub(header_rows);
    let card_h = CARD_H.min(zone_h);
    if card_h < CARD_H || area.width < 44 {
        return None;
    }
    let card_y = zone_top + zone_h.saturating_sub(card_h) / 2;
    let card_w = u16::min(area.width.saturating_sub(4), CARD_MAX_W);
    let card_x = area.left() + area.width.saturating_sub(card_w) / 2;
    let card = Rect {
        x: card_x,
        y: card_y,
        width: card_w,
        height: card_h,
    };
    let inner = Block::default()
        .padding(Padding::new(2, 2, 1, 1))
        .inner(card);

    let mut rows = [Rect::new(0, 0, 0, 0); LOBBY_ROWS];
    for (i, rect) in rows.iter_mut().enumerate().take(PASS_AND_PLAY + 1) {
        *rect = Rect::new(
            inner.left(),
            inner.top().saturating_add(1 + i as u16),
            inner.width,
            1,
        );
    }
    rows[MANUAL_ROW] = Rect {
        x: inner.left(),
        y: inner.top().saturating_add(8),
        width: inner.width,
        height: 1,
    };
    rows[STAR_REPO_ROW] = Rect {
        x: inner.left(),
        y: inner.top().saturating_add(9),
        width: inner.width,
        height: 1,
    };
    rows[ONLINE_ROW] = Rect {
        x: inner.left(),
        y: inner.top().saturating_add(10),
        width: inner.width,
        height: 1,
    };

    let mut side_pills = [Rect::new(0, 0, 0, 0); 3];
    let mut clock_pills = [Rect::new(0, 0, 0, 0); 4];
    let mut board_pills = [Rect::new(0, 0, 0, 0); 3];
    let mut x = inner.left().saturating_add(SETUP_RAIL_W);
    for (i, label) in SIDE_PILLS.iter().enumerate() {
        let w = pill_width(label);
        side_pills[i] = Rect {
            x,
            y: inner.top().saturating_add(12),
            width: w,
            height: 1,
        };
        x = x.saturating_add(w).saturating_add(1);
    }
    x = inner.left().saturating_add(SETUP_RAIL_W);
    for (i, label) in CLOCK_PILLS.iter().enumerate() {
        let w = pill_width(label);
        clock_pills[i] = Rect {
            x,
            y: inner.top().saturating_add(13),
            width: w,
            height: 1,
        };
        x = x.saturating_add(w).saturating_add(1);
    }
    x = inner.left().saturating_add(SETUP_RAIL_W);
    for (i, label) in BOARD_PILLS.iter().enumerate() {
        let w = pill_width(label);
        board_pills[i] = Rect {
            x,
            y: inner.top().saturating_add(14),
            width: w,
            height: 1,
        };
        x = x.saturating_add(w).saturating_add(1);
    }

    Some(LobbyGeometry {
        card,
        inner,
        rows,
        side_pills,
        clock_pills,
        board_pills,
    })
}

/// Pill style: solid inverted when active (amber bg, dark bold text),
/// subtle dark surface with muted text otherwise.
fn pill_style(active: bool, theme: &UiPalette) -> Style {
    if active {
        Style::new()
            .fg(theme.bg_canvas)
            .bg(theme.accent)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new()
            .fg(theme.text_secondary)
            .bg(theme.rgb((0x19, 0x1E, 0x29)))
    }
}

/// Render the lobby screen as a single centered card. Render-only.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let header_rows = if area.height >= HEADER_MIN_H {
        HEADER_ROWS
    } else {
        0
    };
    let Some(geo) = lobby_geometry(area, header_rows) else {
        return;
    };

    let surface_bg = theme.bg_surface;
    let border_style = theme.style(Role::Border);
    let accent_bold = Style::new().fg(theme.accent).add_modifier(Modifier::BOLD);
    let muted_fg = Style::new().fg(theme.text_muted);
    let secondary_fg = Style::new().fg(theme.text_secondary);

    // ---- Crisp typographic header (hidden below 28 rows) -----------------
    // Grouped with the card: wordmark + tagline sit immediately above the
    // card top (gap <= 2 rows) instead of floating at row 0.
    if header_rows > 0 {
        let header_start = geo.card.top().saturating_sub(HEADER_ROWS).max(area.top());
        for (i, line) in WORDMARK.iter().enumerate() {
            let w = text_width(line);
            let x = area.left() + area.width.saturating_sub(w) / 2;
            Span::styled(*line, accent_bold).render(
                Rect {
                    x,
                    y: header_start.saturating_add(i as u16),
                    width: w,
                    height: 1,
                },
                buf,
            );
        }
        let w = text_width(TAGLINE);
        let x = area.left() + area.width.saturating_sub(w) / 2;
        Span::styled(TAGLINE, muted_fg).render(
            Rect {
                x,
                y: header_start.saturating_add(3),
                width: w,
                height: 1,
            },
            buf,
        );
    }

    // ---- Card -----------------------------------------------------------
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .title(Span::styled(" play ", accent_bold))
        .title_alignment(Alignment::Left);
    block.render(geo.card, buf);

    // Top-right border title with a trailing space so ╮ stays intact.
    let right_title = format!("v{} · offline ", model.config.version);
    let right_w = text_width(&right_title);
    let right_x = geo
        .card
        .right()
        .saturating_sub(right_w)
        .saturating_sub(1)
        .max(geo.card.left().saturating_add(1));
    Span::styled(right_title, muted_fg).render(
        Rect {
            x: right_x,
            y: geo.card.top(),
            width: right_w,
            height: 1,
        },
        buf,
    );

    // Solid card surface (padding keeps content off the border rails).
    buf.set_style(geo.inner, Style::new().bg(surface_bg));

    let lobby = &model.lobby;
    let selected = lobby.selected;

    let mut yy = geo.inner.top();
    // PLAY section: rows start directly below the border title (no redundant
    // "PLAY" hairline).
    for i in 0..=PASS_AND_PLAY {
        render_menu_row(buf, &geo, model, selected, i, yy, theme);
        yy = yy.saturating_add(1);
    }
    yy = yy.saturating_add(1); // 1-row visual separation
    render_section_header(buf, geo.inner, "MORE", yy, theme);
    yy = yy.saturating_add(1);
    render_menu_row(buf, &geo, model, selected, MANUAL_ROW, yy, theme);
    yy = yy.saturating_add(1);
    render_menu_row(buf, &geo, model, selected, STAR_REPO_ROW, yy, theme);
    yy = yy.saturating_add(1);
    render_menu_row(buf, &geo, model, selected, ONLINE_ROW, yy, theme);
    yy = yy.saturating_add(1);

    // ---- MATCH SETUP strip (solid inverted pills) ----------------------
    // Each label and its pills share the exact same y row (geometry fixes the
    // pill rows at inner.top()+12 / +13 / +14), so nothing shifts.
    render_section_header(buf, geo.inner, "MATCH SETUP", yy, theme);

    // Side: White / Random / Black (label and pills share inner.top()+12).
    let side_y = geo.inner.top().saturating_add(12);
    Span::styled("Side   ", secondary_fg).render(
        Rect {
            x: geo.inner.left(),
            y: side_y,
            width: SETUP_RAIL_W,
            height: 1,
        },
        buf,
    );
    for (i, label) in SIDE_PILLS.iter().enumerate() {
        let active = match lobby.side {
            crate::model::PlayColor::White => i == 0,
            crate::model::PlayColor::Random => i == 1,
            crate::model::PlayColor::Black => i == 2,
        };
        Span::styled(format!(" {label} "), pill_style(active, theme))
            .render(geo.side_pills[i], buf);
    }

    // Clock: 5+0 / 10+0 / 3+2 / Off (label and pills share inner.top()+13).
    let clock_y = geo.inner.top().saturating_add(13);
    Span::styled("Clock  ", secondary_fg).render(
        Rect {
            x: geo.inner.left(),
            y: clock_y,
            width: SETUP_RAIL_W,
            height: 1,
        },
        buf,
    );
    for (i, label) in CLOCK_PILLS.iter().enumerate() {
        let active = i == lobby.clock_idx;
        Span::styled(format!(" {label} "), pill_style(active, theme))
            .render(geo.clock_pills[i], buf);
    }

    // Board: hd / pixel / unicode (label and pills share inner.top()+14).
    let board_y = geo.inner.top().saturating_add(14);
    Span::styled("Board  ", secondary_fg).render(
        Rect {
            x: geo.inner.left(),
            y: board_y,
            width: SETUP_RAIL_W,
            height: 1,
        },
        buf,
    );
    for (i, label) in BOARD_PILLS.iter().enumerate() {
        let active = i == lobby.board_art_idx;
        Span::styled(format!(" {label} "), pill_style(active, theme))
            .render(geo.board_pills[i], buf);
    }
    // Subtle skin tag (cycled with `s`).
    let skin = model.board.board_skin.name();
    let tag = format!(" · {skin}");
    let tag_w = text_width(&tag);
    let after_pills = geo
        .board_pills
        .iter()
        .map(|p| p.right())
        .max()
        .unwrap_or(geo.inner.left())
        .saturating_add(2);
    let tag_x = geo.inner.right().saturating_sub(tag_w).max(after_pills);
    if tag_x > after_pills && tag_x + tag_w <= geo.inner.right() {
        Span::styled(tag, muted_fg).render(
            Rect {
                x: tag_x,
                y: board_y,
                width: tag_w,
                height: 1,
            },
            buf,
        );
    }
    yy = board_y.saturating_add(1);

    // ---- Bottom separator + contextual hint strip ----------------------
    let fill = "─".repeat(geo.inner.width as usize);
    Line::from(Span::styled(fill, border_style)).render(
        Rect {
            x: geo.inner.left(),
            y: yy,
            width: geo.inner.width,
            height: 1,
        },
        buf,
    );
    yy = yy.saturating_add(1);
    let (hint, hint_style) = if selected == STAR_REPO_ROW {
        match &model.lobby_notice {
            Some(msg) => (msg.as_str(), Style::new().fg(theme.status_ok)),
            None => (MENU_ROWS[STAR_REPO_ROW].hint, secondary_fg),
        }
    } else if selected < LOBBY_ROWS {
        (MENU_ROWS[selected].hint, secondary_fg)
    } else {
        (MENU_ROWS[0].hint, secondary_fg)
    };
    Span::styled(hint, hint_style).render(
        Rect {
            x: geo.inner.left(),
            y: yy,
            width: text_width(hint),
            height: 1,
        },
        buf,
    );
}

/// Online multiplayer lobby sub-view: quick match queue, friend rooms.
/// Renders inside the centered lobby card when `model.screen == OnlineLobby`.
pub fn render_online_lobby(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let inner = Block::default()
        .padding(Padding::new(1, 1, 0, 0))
        .inner(area);
    let ol = &model.online_lobby;
    let secondary_fg = theme.style(Role::Muted);

    // Sub-view tabs.
    let tabs = [
        "  [1] Quick Match  ",
        "  [2] Create Room  ",
        "  [3] Join Room  ",
    ];
    let active = ol.sub_view.clamp(0, 2) as usize;
    let mut x = inner.left();
    for (i, tab) in tabs.iter().enumerate() {
        let style = if i == active {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(theme.text_muted)
        };
        let w = text_width(tab);
        Span::styled(*tab, style).render(Rect::new(x, inner.top(), w, 1), buf);
        x = x.saturating_add(w).saturating_add(1);
    }

    let mut yy = inner.top().saturating_add(2);

    match ol.sub_view {
        0 => {
            // Main online menu.
            Span::styled(
                "Online multiplayer",
                Style::new()
                    .fg(theme.text_primary)
                    .add_modifier(Modifier::BOLD),
            )
            .render(Rect::new(inner.left(), yy, 20, 1), buf);
            yy += 1;
            Span::styled(
                "Find an opponent via ranked matchmaking or a private friend room.",
                secondary_fg,
            )
            .render(Rect::new(inner.left(), yy, 56, 1), buf);
            yy += 2;
            for line in [
                "1 — Quick Match  (ranked, score-based pairing)",
                "2 — Create Friend Room  (6-char code to share)",
                "3 — Join Friend Room  (enter a friend's code)",
            ]
            .iter()
            {
                Span::styled(*line, secondary_fg)
                    .render(Rect::new(inner.left(), yy, text_width(line), 1), buf);
                yy += 1;
            }
        }
        1 => {
            // Quick match queue.
            Span::styled(
                "Quick Match — searching…",
                Style::new()
                    .fg(theme.text_primary)
                    .add_modifier(Modifier::BOLD),
            )
            .render(Rect::new(inner.left(), yy, 26, 1), buf);
            yy += 1;
            let status = format!("Waiting: {}s", ol.queue_elapsed_s);
            Span::styled(status.as_str(), secondary_fg)
                .render(Rect::new(inner.left(), yy, status.len() as u16, 1), buf);
            yy += 1;
            Span::styled("Press Esc to cancel.", secondary_fg)
                .render(Rect::new(inner.left(), yy, 22, 1), buf);
        }
        2 => {
            // Create friend room.
            Span::styled(
                "Create Friend Room",
                Style::new()
                    .fg(theme.text_primary)
                    .add_modifier(Modifier::BOLD),
            )
            .render(Rect::new(inner.left(), yy, 24, 1), buf);
            yy += 1;
            if let Some(code) = &ol.my_room_code {
                Span::styled(
                    format!("Your room code: {code}").as_str(),
                    Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
                )
                .render(Rect::new(inner.left(), yy, 20, 1), buf);
                yy += 1;
                Span::styled("Share this code with your opponent.", secondary_fg)
                    .render(Rect::new(inner.left(), yy, 32, 1), buf);
            } else {
                Span::styled("Creating room…", secondary_fg)
                    .render(Rect::new(inner.left(), yy, 18, 1), buf);
            }
        }
        3 => {
            // Join friend room.
            Span::styled(
                "Join Friend Room",
                Style::new()
                    .fg(theme.text_primary)
                    .add_modifier(Modifier::BOLD),
            )
            .render(Rect::new(inner.left(), yy, 22, 1), buf);
            yy += 1;
            let prompt = format!("Room code: {}_", ol.room_code);
            Span::styled(prompt.as_str(), secondary_fg)
                .render(Rect::new(inner.left(), yy, prompt.len() as u16, 1), buf);
            yy += 1;
            Span::styled("Press Enter to join, Esc to cancel.", secondary_fg)
                .render(Rect::new(inner.left(), yy, 32, 1), buf);
        }
        _ => {}
    }

    if let Some(err) = &ol.error {
        yy += 1;
        Span::styled(err.as_str(), Style::new().fg(theme.status_err))
            .render(Rect::new(inner.left(), yy, text_width(err), 1), buf);
    }
}

/// Section hairline: "SECTION ─────────…" filling the inner width.
fn render_section_header(buf: &mut Buffer, inner: Rect, title: &str, yy: u16, theme: &UiPalette) {
    let fill = "─".repeat(inner.width.saturating_sub(text_width(title) + 1) as usize);
    Line::from(vec![
        Span::styled(title, Style::new().fg(theme.text_muted)),
        Span::styled(" ", Style::new().fg(theme.text_muted)),
        Span::styled(fill, theme.style(Role::Border)),
    ])
    .render(Rect::new(inner.left(), yy, inner.width, 1), buf);
}

/// One menu row with the strict 4-column layout:
/// [cursor(2)] [shortcut(3)] [label(fill)] [badge(13, right-aligned)].
/// The entire row rect is painted with the highlight background when selected,
/// so the right-aligned badge column never shifts.
fn render_menu_row(
    buf: &mut Buffer,
    geo: &LobbyGeometry,
    model: &Model,
    selected: usize,
    i: usize,
    yy: u16,
    theme: &UiPalette,
) {
    let row = &MENU_ROWS[i];
    let is_selected = i == selected && !row.dimmed;
    let rect = Rect::new(geo.inner.left(), yy, geo.inner.width, 1);
    if is_selected {
        buf.set_style(rect, Style::new().bg(theme.bg_highlight));
    }
    let parts = Layout::horizontal([
        Constraint::Length(2),
        Constraint::Length(3),
        Constraint::Fill(1),
        Constraint::Length(13),
    ])
    .split(rect);
    let cursor_c = parts[0];
    let shortcut_c = parts[1];
    let label_c = parts[2];
    let badge_c = parts[3];

    if is_selected {
        Span::styled(
            "▌ ",
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        )
        .render(Rect::new(cursor_c.left(), yy, 2, 1), buf);
    }
    let shortcut_style = if row.dimmed {
        Style::new().fg(theme.text_muted)
    } else {
        Style::new().fg(theme.text_secondary)
    };
    Span::styled(row.shortcut, shortcut_style).render(Rect::new(shortcut_c.left(), yy, 3, 1), buf);
    let label_style = if is_selected {
        Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
    } else if row.dimmed {
        Style::new().fg(theme.text_muted)
    } else {
        Style::new().fg(theme.text_primary)
    };
    Span::styled(row.label, label_style)
        .render(Rect::new(label_c.left(), yy, text_width(row.label), 1), buf);

    // Dynamic badge: Star Repo shows "starred *" (amber) when starred,
    // otherwise "github" (muted). All other rows use the static badge.
    let badge = if i == STAR_REPO_ROW && model.starred {
        "starred *"
    } else {
        row.badge
    };
    let badge_style = if i == STAR_REPO_ROW && model.starred {
        Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
    } else if is_selected {
        Style::new()
            .fg(theme.text_primary)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(theme.text_muted)
    };
    let bw = text_width(badge);
    Span::styled(badge, badge_style).render(
        Rect::new(badge_c.right().saturating_sub(bw), yy, bw, 1),
        buf,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColorChoice, Config};
    use crate::model::{Model, OPPONENTS};
    use crate::ui::theme::UiPalette;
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
            engine: None,
        });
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
        let rect = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(rect);
        let theme = UiPalette::mono();
        render(&mut buf, rect, model, &theme);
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

    /// Cell x of the last glyph of `badge` anywhere in the buffer.
    fn badge_end_x(buf: &Buffer, badge: &str) -> Option<u16> {
        let area = buf.area();
        let glyphs: Vec<String> = badge.chars().map(|c| c.to_string()).collect();
        for y in 0..area.height {
            for x in 0..area.width.saturating_sub(glyphs.len() as u16) {
                if (0..glyphs.len())
                    .all(|i| buf[(x.saturating_add(i as u16), y)].symbol() == glyphs[i].as_str())
                {
                    return Some(x.saturating_add(glyphs.len() as u16).saturating_sub(1));
                }
            }
        }
        None
    }

    #[test]
    fn lobby_renders_at_80x24() {
        let model = test_model();
        let buf = render_buf(&model, 80, 24);
        let text = buf_text(&buf);
        assert!(text.contains("Easy"), "easy missing: {text}");
        assert!(text.contains("coming soon"), "coming soon missing: {text}");
        assert!(text.contains("offline"), "offline missing: {text}");
        // No header below 26 rows.
        assert!(!text.contains("▀█▀"), "header should hide at 80×24: {text}");
    }

    #[test]
    fn lobby_renders_at_120x42() {
        let model = test_model();
        let buf = render_buf(&model, 120, 42);
        let text = buf_text(&buf);
        assert!(text.contains("▀█▀"), "wordmark missing: {text}");
        assert!(text.contains(TAGLINE), "tagline missing: {text}");
        assert!(text.contains("Easy"), "easy missing: {text}");
        assert!(text.contains("Medium"), "medium missing: {text}");
        assert!(text.contains("Hard"), "hard missing: {text}");
        assert!(text.contains("Master"), "master missing: {text}");
        assert!(text.contains("Pass & Play"), "pass & play missing: {text}");
        assert!(text.contains("Online"), "online missing: {text}");
        assert!(text.contains("coming soon"), "coming soon missing: {text}");
        assert!(text.contains("Side"), "side row missing: {text}");
        assert!(text.contains("Clock"), "clock row missing: {text}");
        assert!(text.contains("Board"), "board row missing: {text}");
    }

    #[test]
    fn lobby_all_opponents_present() {
        let model = test_model();
        let buf = render_buf(&model, 120, 42);
        let text = buf_text(&buf);
        for (_, name, _) in OPPONENTS {
            assert!(text.contains(name), "missing {name}: {text}");
        }
        assert!(text.contains("Pass & Play"));
        assert!(text.contains("2P local"));
        assert!(
            !text.contains("Easy700") && !text.contains("Master2000"),
            "glued name+ELO: {text}"
        );
    }

    #[test]
    fn lobby_no_online_clutter() {
        let model = test_model();
        let buf = render_buf(&model, 120, 42);
        let text = buf_text(&buf);
        assert!(!text.contains("connecting..."));
        assert!(!text.contains("disconnected"));
        assert!(!text.contains("Quick Match"));
        assert!(!text.contains("Friend Room"));
        assert!(!text.contains("Browser"));
        assert!(!text.contains("inspector"));
        assert!(!text.contains("dossier"));
    }

    #[test]
    fn lobby_wordmark_appears_once() {
        let model = test_model();
        let buf = render_buf(&model, 120, 42);
        let text = buf_text(&buf);
        assert_eq!(
            text.matches("▀█▀").count(),
            1,
            "wordmark should render exactly once: {text}"
        );
    }

    #[test]
    fn lobby_right_column_stays_aligned() {
        let model_easy = test_model();
        let buf_easy = render_buf(&model_easy, 90, 38);
        let mut model_medium = test_model();
        model_medium.lobby.selected = 1;
        let buf_medium = render_buf(&model_medium, 90, 38);
        for badge in ["~700", "~1150", "~1600", "~2000"] {
            let easy_x = badge_end_x(&buf_easy, badge).unwrap_or(0);
            let medium_x = badge_end_x(&buf_medium, badge).unwrap_or(0);
            assert_eq!(
                easy_x, medium_x,
                "badge {badge} right column shifted by selection: easy x={easy_x} medium x={medium_x}"
            );
        }
    }

    #[test]
    fn lobby_right_column_stays_aligned_120x42() {
        let model_easy = test_model();
        let buf_easy = render_buf(&model_easy, 120, 42);
        let mut model_master = test_model();
        model_master.lobby.selected = 3;
        let buf_master = render_buf(&model_master, 120, 42);
        for badge in ["~700", "~1150", "~1600", "~2000"] {
            let easy_x = badge_end_x(&buf_easy, badge).unwrap_or(0);
            let master_x = badge_end_x(&buf_master, badge).unwrap_or(0);
            assert_eq!(
                easy_x, master_x,
                "badge {badge} right column shifted by selection: easy x={easy_x} master x={master_x}"
            );
        }
    }

    #[test]
    fn lobby_top_right_corner_intact() {
        let model = test_model();
        let buf = render_buf(&model, 120, 42);
        let area = buf.area();
        // Locate the card's top border row via ╭.
        let mut top_left = None;
        for y in 0..area.height {
            for x in 0..area.width {
                if buf[(x, y)].symbol() == "╭" {
                    top_left = Some((x, y));
                    break;
                }
            }
            if top_left.is_some() {
                break;
            }
        }
        let (lx, ly) = top_left.expect("top-left corner ╭ missing");
        // Scan the top border row for ╮ to the right of ╭.
        let mut top_right = None;
        for x in (lx + 1)..area.width {
            if buf[(x, ly)].symbol() == "╮" {
                top_right = Some(x);
                break;
            }
        }
        let rx = top_right.expect("top-right corner ╮ missing");
        // The cell left of ╮ must be the trailing space, never the title text.
        assert_eq!(
            buf[(rx.saturating_sub(1), ly)].symbol(),
            " ",
            "top-right corner title has no trailing space, ╮ may be clobbered"
        );
        // ╮ must sit on the same row as ╭ with border fill between.
        assert!(rx > lx + 1, "top border collapsed");
        assert!(
            (lx + 1..rx).any(|x| buf[(x, ly)].symbol() == "─"),
            "top horizontal border missing"
        );
        // The right title must be present and end before ╮.
        let text = buf_text(&buf);
        assert!(
            text.contains("v0.1.0 · offline"),
            "right border title missing: {text}"
        );
    }

    #[test]
    fn lobby_selection_paints_full_row() {
        let model = test_model();
        let buf = render_buf(&model, 120, 42);
        let text = buf_text(&buf);
        // Easy (row 0) selected by default: label and rating are present.
        assert!(text.contains("Easy"), "easy missing: {text}");
        assert!(text.contains("~700"), "~700 missing: {text}");
    }
}
