//! Top-level view: dispatches to screen widgets. Render-only.

use crate::model::{Model, Screen};
use crate::ui::theme::{Role, UiPalette};
use crate::ui::widgets::{apply_theme, frame};
use crate::ui::{board, chat, help, history, lobby, status};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Widget};

/// Render the full frame for `model` into `buf`.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, tick: u64) {
    let theme = apply_theme(model.config.color, model.config.ascii);

    // Startup splash: covers every screen until it is done / skipped.
    if model.splash.active && !model.splash.is_done() {
        crate::ui::anim::splash::render_splash(buf, area, &model.splash, &theme, tick);
        return;
    }

    // Manual pager: reachable from any screen, covers the current screen.
    if model.manual.is_open() {
        crate::ui::manual::render_manual(
            buf,
            area,
            &model.manual,
            &theme,
            area.height.saturating_sub(4),
        );
        return;
    }

    // Background.
    let bg = ratatui::widgets::Block::default().style(theme.style(Role::Bg));
    bg.render(area, buf);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(4)])
        .split(area);

    match model.screen {
        Screen::Connect => render_connect(buf, chunks[0], model, &theme),
        Screen::Lobby => lobby::render(buf, chunks[0], model, &theme, tick),
        Screen::Match => {
            let zen = model.board.zen_mode;
            // Fixed sidebar length so it can never be starved or clipped;
            // the board pane gets the remaining width via Fill(1). In Zen Mode
            // the sidebar collapses to 0 so the board fills full width.
            let sidebar_w = if zen {
                0
            } else if area.width >= 125 {
                34
            } else if area.width >= 96 {
                28
            } else {
                24
            };
            // Optional 1-line clock top bar in Zen Mode.
            let (clock_area, board_main_area) = if zen {
                let split =
                    Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(chunks[0]);
                (Some(split[0]), split[1])
            } else {
                (None, chunks[0])
            };
            let [board_pane, sidebar_pane] =
                Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_w)])
                    .spacing(1)
                    .areas(board_main_area);
            board::BoardWidget::render(buf, board_pane, model, &theme);
            if zen {
                if let Some(clock_area) = clock_area {
                    render_zen_clock_bar(buf, clock_area, model, &theme);
                }
            }
            if sidebar_w > 0 {
                let right_chunks = if model.config.offline {
                    Layout::default()
                        .direction(Direction::Vertical)
                        .constraints([
                            Constraint::Length(4),
                            Constraint::Min(0),
                            Constraint::Length(4),
                        ])
                        .split(sidebar_pane)
                } else {
                    Layout::default()
                        .direction(Direction::Vertical)
                        .constraints([
                            Constraint::Length(4),
                            Constraint::Min(0),
                            Constraint::Length(4),
                            Constraint::Length(8),
                        ])
                        .split(sidebar_pane)
                };
                render_player_bar(buf, right_chunks[0], model, &theme, false);
                history::HistoryWidget::render(buf, right_chunks[1], model, &theme);
                render_player_bar(buf, right_chunks[2], model, &theme, true);
                if !model.config.offline {
                    chat::ChatWidget::render(
                        buf,
                        right_chunks[3],
                        model,
                        &theme,
                        matches!(model.board.focus, crate::model::FocusMode::Chat),
                    );
                }
            }
            if model.board.command.open {
                render_command_palette(buf, board_pane, model, &theme);
            }
            status::render(buf, chunks[1], model, &theme, tick);
        }
        Screen::Browser => {
            crate::ui::browser::render_browser(buf, chunks[0], &model.browser, &theme, tick);
        }
    }

    // Command palette overlay (on top of any screen).
    if model.palette.is_open() {
        crate::ui::palette::render_palette(buf, area, &model.palette, &theme);
    }

    // Overlays (rendered full-screen over everything).
    if model.show_help {
        help::HelpOverlay::render(buf, area, &theme);
    }
    if model.board.resign_confirm.shown && !model.board.game_over.shown {
        if let Some(rect) = resign_modal_rect(area) {
            render_resign_confirm(buf, rect, &theme);
        }
    }
    if model.board.game_over.shown {
        if let Some(rect) = game_over_modal_rect(area) {
            render_game_over(buf, rect, model, &theme);
        }
    }
    if model.error.is_some() {
        render_error(buf, area, model, &theme);
    }
}

fn render_player_bar(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, is_me: bool) {
    use crate::chess::board::{Color, PieceKind};
    use crate::ui::theme::PIECE_MATERIAL;
    use ratatui::style::Modifier;
    use ratatui::widgets::{Block, BorderType, Borders, Paragraph};

    let b = &model.board;
    let my_color = b.my_color.unwrap_or(Color::White);
    let player_color = if is_me {
        my_color
    } else {
        match my_color {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    };
    let clock_ms = match player_color {
        Color::White => b.clocks_white_ms,
        Color::Black => b.clocks_black_ms,
    };
    let captured: &[PieceKind] = match player_color {
        Color::White => &b.captured_black,
        Color::Black => &b.captured_white,
    };
    let opp_captured: &[PieceKind] = match player_color {
        Color::White => &b.captured_white,
        Color::Black => &b.captured_black,
    };
    let name = if is_me {
        model
            .user
            .as_ref()
            .map(|u| u.username.clone())
            .unwrap_or_else(|| "you".to_string())
    } else if b.opponent_name.is_empty() {
        "opponent".to_string()
    } else {
        b.opponent_name.clone()
    };
    let bot_badge = if !is_me && b.opponent_is_bot {
        " [BOT]"
    } else {
        ""
    };

    let is_turn = b.side_to_move == player_color && !b.game_over.shown;
    let indicator = if is_me {
        if is_turn {
            "● YOUR TURN"
        } else {
            ""
        }
    } else if is_turn {
        if b.local_bot_active || b.opponent_is_bot {
            "◌ THINKING..."
        } else {
            "● THEIR TURN"
        }
    } else {
        ""
    };

    let title_style = if is_turn {
        theme.style(Role::Success).add_modifier(Modifier::BOLD)
    } else {
        theme.style(Role::Fg)
    };
    let border_style = if is_turn {
        theme.style(Role::Success)
    } else {
        theme.style(Role::Border)
    };

    let captured_glyphs: String = captured
        .iter()
        .map(|k| match (k, player_color) {
            (PieceKind::Pawn, Color::White) => "♟",
            (PieceKind::Knight, Color::White) => "♞",
            (PieceKind::Bishop, Color::White) => "♝",
            (PieceKind::Rook, Color::White) => "♜",
            (PieceKind::Queen, Color::White) => "♛",
            (PieceKind::King, Color::White) => "♚",
            (PieceKind::Pawn, Color::Black) => "♙",
            (PieceKind::Knight, Color::Black) => "♘",
            (PieceKind::Bishop, Color::Black) => "♗",
            (PieceKind::Rook, Color::Black) => "♖",
            (PieceKind::Queen, Color::Black) => "♕",
            (PieceKind::King, Color::Black) => "♔",
        })
        .collect();
    let mine: u32 = captured.iter().map(|k| PIECE_MATERIAL[*k as usize]).sum();
    let theirs: u32 = opp_captured
        .iter()
        .map(|k| PIECE_MATERIAL[*k as usize])
        .sum();
    let advantage = match (mine as i32 - theirs as i32).cmp(&0) {
        std::cmp::Ordering::Greater => format!(" +{}", mine as i32 - theirs as i32),
        std::cmp::Ordering::Less => format!(" {}", mine as i32 - theirs as i32),
        std::cmp::Ordering::Equal => String::new(),
    };
    // Transient `+1` / `+3` / `+5` / `+9` badge on the capturing side for
    // ~900 ms after the capture lands.
    let capture_badge = b
        .capture_badge
        .filter(|(color, _, at)| {
            *color == player_color && at.elapsed() < std::time::Duration::from_millis(900)
        })
        .map(|(_, value, _)| value);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style);
    let inner = block.inner(area);
    block.render(area, buf);

    let clock = format_clock(clock_ms);
    let mut material_spans = vec![
        Span::styled(format!(" {clock}"), theme.style(Role::Accent)),
        Span::styled(
            format!("  {captured_glyphs}{advantage}"),
            theme.style(Role::Muted),
        ),
    ];
    if let Some(value) = capture_badge {
        material_spans.push(Span::styled(
            format!(" +{value}"),
            theme.style(Role::Warn).add_modifier(Modifier::BOLD),
        ));
    }
    let lines = vec![
        Line::from(vec![
            Span::styled(format!(" {name}{bot_badge}"), title_style),
            Span::styled(format!("  {indicator}"), theme.style(Role::Success)),
        ]),
        Line::from(material_spans),
    ];
    Paragraph::new(lines).render(inner, buf);
}

fn format_clock(ms: i32) -> String {
    let total = ms.max(0) / 1000;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}

pub fn board_panel_rect(area: Rect, model: &Model) -> Rect {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(4)])
        .split(area);
    let sidebar_w = if model.board.zen_mode {
        0
    } else if area.width >= 125 {
        34
    } else if area.width >= 96 {
        28
    } else {
        24
    };
    let [board_pane, _sidebar] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_w)])
            .spacing(1)
            .areas(chunks[0]);
    board_pane
}

fn resign_modal_rect(area: Rect) -> Option<Rect> {
    let w = u16::min(32, area.width.saturating_sub(2));
    let x = area.left() + (area.width.saturating_sub(w)) / 2;
    let y = area.top() + area.height / 3;
    Some(Rect {
        x,
        y,
        width: w,
        height: 6,
    })
}

pub(crate) fn game_over_modal_rect(area: Rect) -> Option<Rect> {
    let w = u16::min(80, area.width.saturating_sub(2));
    let h = u16::min(16, area.height.saturating_sub(2));
    let x = area.left() + (area.width.saturating_sub(w)) / 2;
    let y = area.top() + area.height / 4;
    Some(Rect {
        x,
        y,
        width: w,
        height: h,
    })
}

/// The rect of the active modal popup, if one is open. Used by the animation
/// layer to play the entrance effect over the exact same area.
pub fn modal_rect(area: Rect, model: &Model) -> Option<Rect> {
    if model.board.game_over.shown {
        game_over_modal_rect(area)
    } else if model.board.resign_confirm.shown {
        resign_modal_rect(area)
    } else {
        None
    }
}

fn render_connect(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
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

fn render_error(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let text = model.error.as_deref().unwrap_or("");
    let width = area.width.max(20) as usize;
    let inner_w = width.saturating_sub(4);
    let x = area.left() + 2;
    let y = area.top() + area.height / 2;
    let lines: Vec<Line> = vec![
        Line::from(Span::styled("error", theme.style(Role::Error))),
        Line::from(Span::styled(text, theme.style(Role::Fg))),
    ];
    // Clear the area first so nothing bleeds through.
    Clear.render(
        Rect {
            x: x.saturating_sub(1),
            y: y.saturating_sub(1),
            width: inner_w as u16 + 2,
            height: 6,
        },
        buf,
    );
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

fn render_command_palette(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let input = &model.board.command.input;
    let commands = [
        "resign",
        "quit",
        "draw",
        "flip",
        "ascii",
        "help",
        "reconnect",
        "debug",
    ];
    let filtered: Vec<&str> = commands
        .iter()
        .copied()
        .filter(|c| c.starts_with(&input.to_lowercase()))
        .collect();

    let mut lines: Vec<Line> = vec![];
    lines.push(Line::from(Span::styled(
        format!(":{}", input),
        theme.style(Role::Fg),
    )));
    if input.is_empty() {
        for c in commands {
            lines.push(Line::from(Span::styled(
                format!("  {c}"),
                theme.style(Role::Muted),
            )));
        }
    } else if filtered.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("unknown command: {input}"),
            theme.style(Role::Error),
        )));
    } else {
        for c in filtered.iter().take(6) {
            lines.push(Line::from(Span::styled(
                format!("  {c}"),
                theme.style(Role::Fg),
            )));
        }
        if filtered.len() > 6 {
            lines.push(Line::from(Span::styled(
                format!("  ... {} more", filtered.len() - 6),
                theme.style(Role::Muted),
            )));
        }
    }

    let h = (lines.len() + 2).clamp(2, 9) as u16;
    let y = area.top() + area.height.saturating_sub(h + 2);
    let rect = Rect {
        x: area.left(),
        y,
        width: area.width,
        height: h,
    };
    let inner = frame(buf, rect, Some("commands"), theme.style(Role::Accent));
    let height = inner.height as usize;
    let limit = height;
    for (i, line) in lines.iter().enumerate() {
        if i >= limit {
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

/// Paint a solid modal background so content behind the popup cannot bleed
/// through. Uses the deep charcoal canvas colour (`#18181B`) in colour mode.
fn fill_modal_bg(buf: &mut Buffer, rect: Rect, theme: &UiPalette) {
    use ratatui::style::{Color, Style};
    let bg = if theme.bg_canvas == Color::Reset {
        Color::Reset
    } else {
        Color::Rgb(0x18, 0x18, 0x1B)
    };
    ratatui::widgets::Block::default()
        .style(Style::new().bg(bg))
        .render(rect, buf);
}

fn render_resign_confirm(buf: &mut Buffer, rect: Rect, theme: &UiPalette) {
    // Clear first so nothing bleeds through.
    Clear.render(rect, buf);
    fill_modal_bg(buf, rect, theme);
    let inner = frame(buf, rect, Some("resign"), theme.style(Role::Warn));
    let lines: Vec<Line> = vec![
        Line::from(""),
        Line::from(Span::styled("resign the game?", theme.style(Role::Fg))),
        Line::from(""),
        Line::from(Span::styled(
            "  y = resign   n = cancel",
            theme.style(Role::Muted),
        )),
    ];
    let _: ratatui::text::Text = lines.iter().cloned().collect();
    let height = inner.height as usize;
    let limit = height;
    for (i, line) in lines.iter().enumerate() {
        if i >= limit {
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

fn render_game_over(buf: &mut Buffer, rect: Rect, model: &Model, theme: &UiPalette) {
    let go = &model.board.game_over;
    // Clear first so nothing bleeds through.
    Clear.render(rect, buf);
    fill_modal_bg(buf, rect, theme);
    let inner = frame(buf, rect, Some("game over"), theme.style(Role::Error));

    let title = game_over_title(go);
    let header = game_over_header(&title);

    let final_move = go.final_move.as_deref().unwrap_or("—");
    let total_moves = model.board.move_history.len();
    let opening = crate::chess::openings::detect_opening(&model.board.move_history)
        .map(|o| format!("{} · {}", o.eco, o.name))
        .unwrap_or_else(|| "—".to_string());
    let material = {
        use crate::chess::engine::Engine;
        let engine = Engine::from_fen_or_start(model.board.display_fen());
        let bal = engine.material_balance();
        match bal.cmp(&0) {
            std::cmp::Ordering::Greater => format!("+{} (White)", bal / 100),
            std::cmp::Ordering::Less => format!("{} (Black)", bal / 100),
            std::cmp::Ordering::Equal => "= (even)".to_string(),
        }
    };
    let delta_text = if model.config.offline {
        String::new()
    } else {
        match go.rating_delta {
            d if d > 0 => format!("rating +{d}"),
            d if d < 0 => format!("rating {d}"),
            _ => "rating 0".to_string(),
        }
    };

    let mut lines: Vec<Line> = Vec::new();
    for hline in header {
        lines.push(Line::from(Span::styled(
            hline,
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("Outcome:  {title}"),
        theme.style(Role::Fg),
    )));
    lines.push(Line::from(Span::styled(
        format!("Final Move:  {final_move}"),
        theme.style(Role::Muted),
    )));
    lines.push(Line::from(Span::styled(
        format!("Total Moves:  {total_moves}"),
        theme.style(Role::Muted),
    )));
    lines.push(Line::from(Span::styled(
        format!("Opening:  {opening}"),
        theme.style(Role::Muted),
    )));
    lines.push(Line::from(Span::styled(
        format!("Material:  {material}"),
        theme.style(Role::Accent),
    )));
    if !delta_text.is_empty() {
        lines.push(Line::from(Span::styled(
            delta_text.to_string(),
            theme.style(Role::Warn),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  [r] Rematch   [i] Inspect Board   [p] Save PGN   [l] Lobby   [q] Quit",
        theme.style(Role::Fg),
    )));
    let height = inner.height as usize;
    for (i, line) in lines.iter().enumerate() {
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

/// Human-readable game-over title (never a raw enum string).
fn game_over_title(go: &crate::model::GameOverModel) -> String {
    let r = go.result.as_str();
    let reason = go.reason.as_str();
    let white_won = r == "white_win" || reason.contains("White wins");
    let black_won = r == "black_win" || reason.contains("Black wins");
    let is_draw = r == "draw" || reason.contains("stalemate") || reason.contains("insufficient");
    let is_timeout = reason.contains("timed out") || r.contains("time");
    let winner = if white_won { "WHITE" } else { "BLACK" };
    if reason.contains("checkmate") {
        format!("CHECKMATE · {winner} WINS")
    } else if reason.contains("stalemate") {
        "STALEMATE · DRAW".to_string()
    } else if reason.contains("insufficient") {
        "DRAW · INSUFFICIENT MATERIAL".to_string()
    } else if is_timeout {
        format!("TIME OUT · {winner} WINS ON TIME")
    } else if is_draw {
        "DRAW".to_string()
    } else if white_won || black_won {
        format!("VICTORY · {winner} WINS")
    } else {
        "GAME OVER".to_string()
    }
}

/// Compact 3-line ASCII header for the game-over modal.
fn game_over_header(title: &str) -> [String; 3] {
    let upper = title.to_ascii_uppercase();
    let pad = " ".repeat(upper.len());
    [
        format!("┌── {upper} ──┐"),
        format!("│  {pad}  │"),
        "└───────────────┘".to_string(),
    ]
}

/// Compact 1-line top bar shown in Zen Mode: opponent name + clock and your
/// clock, so the player still has timing info with the sidebar hidden.
fn render_zen_clock_bar(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use crate::chess::board::Color;
    use ratatui::style::Modifier;
    let b = &model.board;
    let my_color = b.my_color.unwrap_or(Color::White);
    let opp_color = match my_color {
        Color::White => Color::Black,
        Color::Black => Color::White,
    };
    let opp_ms = match opp_color {
        Color::White => b.clocks_white_ms,
        Color::Black => b.clocks_black_ms,
    };
    let my_ms = match my_color {
        Color::White => b.clocks_white_ms,
        Color::Black => b.clocks_black_ms,
    };
    let opp_name = if b.opponent_name.is_empty() {
        "opponent".to_string()
    } else {
        b.opponent_name.clone()
    };
    let bot_badge = if b.opponent_is_bot { " [BOT]" } else { "" };
    let line = format!(
        " {}{}: {}   You: {}   ",
        opp_name,
        bot_badge,
        format_clock(opp_ms),
        format_clock(my_ms)
    );
    let style = theme.style(Role::Muted).add_modifier(Modifier::BOLD);
    Paragraph::new(Line::from(Span::styled(line, style))).render(area, buf);
}
