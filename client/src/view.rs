//! Top-level view: dispatches to screen widgets. Render-only.

use crate::chess::board::Color;
use crate::model::{Model, Screen};
use crate::ui::theme::{Role, UiPalette};
use crate::ui::{board, history, lobby, status};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::widgets::{Block, Padding, Widget};

/// Perspective-aware outcome: one source of truth shared by the result card,
/// player cards, board border, board tiles, and footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeBanner {
    Victory,         // Bot mode: winner == my_color
    Defeat,          // Bot mode: winner != my_color
    Draw,            // Any mode: draw (stalemate, 3-fold, 50-move, material)
    LocalWin(Color), // Pass & Play mode: White or Black wins
}

/// Human-readable score string for each outcome.
pub fn outcome_score(outcome: OutcomeBanner, my_color: Color) -> &'static str {
    match outcome {
        OutcomeBanner::Victory => match my_color {
            Color::White => "1–0",
            Color::Black => "0–1",
        },
        OutcomeBanner::Defeat => match my_color {
            Color::White => "0–1",
            Color::Black => "1–0",
        },
        OutcomeBanner::Draw => "½–½",
        OutcomeBanner::LocalWin(c) => match c {
            Color::White => "1–0",
            Color::Black => "0–1",
        },
    }
}

/// Resolve the outcome banner from the game-over state and local colour.
pub fn resolve_outcome(model: &Model) -> Option<OutcomeBanner> {
    let go = model.board.game_over.as_ref()?;
    let is_draw = go.reason.contains("stalemate")
        || go.reason.contains("threefold")
        || go.reason.contains("50-move")
        || go.reason.contains("insufficient")
        || go.reason.contains("draw");
    let my_color = model.board.my_color.unwrap_or(Color::White);
    if is_draw {
        return Some(OutcomeBanner::Draw);
    }
    let white_won = go.result == "white_win" || go.reason.contains("White wins");
    let winner = if white_won {
        Color::White
    } else {
        Color::Black
    };
    let pass_and_play = model.board.opponent_name == "Pass & Play" || !model.board.opponent_is_bot;
    if pass_and_play {
        return Some(OutcomeBanner::LocalWin(winner));
    }
    if winner == my_color {
        Some(OutcomeBanner::Victory)
    } else {
        Some(OutcomeBanner::Defeat)
    }
}

/// Concise human reason label for the outcome.
pub fn outcome_reason(model: &Model) -> Option<&'static str> {
    let go = model.board.game_over.as_ref()?;
    let r = go.reason.as_str();
    if r.contains("checkmate") {
        Some("Checkmate")
    } else if r.contains("resign") {
        Some("Resignation")
    } else if r.contains("time") || r.contains("timed out") {
        Some("Time out")
    } else if r.contains("stalemate") {
        Some("Stalemate")
    } else if r.contains("threefold") {
        Some("Threefold repetition")
    } else if r.contains("50-move") {
        Some("50-move rule")
    } else if r.contains("insufficient") {
        Some("Insufficient material")
    } else if r.contains("draw") {
        Some("Draw by rules")
    } else {
        None
    }
}

/// Reason detail line (final move + reason + move count).
pub fn outcome_detail(model: &Model) -> Option<String> {
    let go = model.board.game_over.as_ref()?;
    let reason = outcome_reason(model).unwrap_or("Game over");
    let final_move = go.final_move.as_deref().unwrap_or("—");
    let count = model.board.move_history.len().div_ceil(2);
    Some(format!("{reason} · {final_move} · {count} moves"))
}

/// Render the full frame for `model` into `buf`.
pub fn render(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette, _tick: u64) {
    // Background canvas.
    let bg = Block::default().style(theme.style(Role::Bg));
    bg.render(area, buf);

    // Full-screen manual pager: clears the board entirely so no HD board
    // bleed-through is possible on this frame.
    if model.board.show_manual {
        crate::ui::manual::render_manual(buf, area, model, theme);
        return;
    }

    // Full-screen help view: clears the board entirely on this frame.
    if model.show_help {
        crate::ui::help::render_help(buf, area, theme);
        return;
    }

    // Split the root into a main area plus a dedicated full-width 1-row footer
    // so the board panel's bottom border stays clean and the footer never
    // overlaps the board.
    let [main_area, footer_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);

    match model.screen {
        Screen::Connect => render_connect(buf, main_area, model, theme),
        Screen::Lobby => lobby::render(buf, main_area, model, theme),
        Screen::OnlineLobby => lobby::render_online_lobby(buf, main_area, model, theme),
        Screen::OnlineMatch | Screen::Match => render_match(buf, main_area, model, theme),
    }
    status::render(buf, footer_area, model, theme, _tick);
}

/// Sidebar width: wide enough for full clocks (`MM:SS`) and actions on any
/// terminal, narrower on compact screens.
fn sidebar_width(area_width: u16) -> u16 {
    if area_width >= 115 {
        34
    } else if area_width >= 94 {
        30
    } else {
        26
    }
}

/// The match screen: board on the left, sidebar on the right, never
// overlapping.
fn render_match(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let sidebar_w = sidebar_width(area.width);
    let [board_pane, sidebar_pane] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_w)])
            .spacing(1)
            .areas(area);

    board::BoardWidget::render(buf, board_pane, model, theme);
    // Sidebar ends one line above the status footer (main_area already excludes it).
    let sidebar_area = Rect {
        x: sidebar_pane.x,
        y: sidebar_pane.y,
        width: sidebar_pane.width,
        height: area.height,
    };
    render_sidebar(buf, sidebar_area, model, theme);
}
/// The right sidebar: opponent card, a compact contextual card (game over /
/// promotion) when active, the moves card (always visible), and your card.
fn render_sidebar(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    let b = &model.board;

    // Row heights: opponent (4), middle (fills), you (4).
    let [opp_area, middle_area, you_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Fill(1),
            Constraint::Length(4),
        ])
        .areas(area);

    render_opponent_card(buf, opp_area, model, theme);

    let contextual = b.pending_promotion.is_some() || b.game_over.is_some();
    if contextual {
        // Compact contextual card (height 6, never Fill(1)) plus the moves
        // card below it — moves stay visible even after Game Over.
        let [ctx_area, moves_area] = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(6), Constraint::Fill(1)])
            .areas(middle_area);
        if b.pending_promotion.is_some() {
            render_promotion_card(buf, ctx_area, model, theme);
        } else {
            render_game_over_card(buf, ctx_area, model, theme);
        }
        history::HistoryWidget::render(buf, moves_area, model, theme);
    } else {
        history::HistoryWidget::render(buf, middle_area, model, theme);
    }

    render_you_card(buf, you_area, model, theme);
}

fn render_opponent_card(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use ratatui::style::{Color as RtColor, Modifier};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders};

    let b = &model.board;
    let my_color = b.my_color.unwrap_or(Color::White);
    let opp_color = match my_color {
        Color::White => Color::Black,
        Color::Black => Color::White,
    };
    let clock_ms = match opp_color {
        Color::White => b.clocks_white_ms,
        Color::Black => b.clocks_black_ms,
    };
    let clock = crate::view::status::format_clock(clock_ms);
    let name = if b.opponent_name.is_empty() {
        "opponent".to_string()
    } else {
        b.opponent_name.clone()
    };
    let outcome = resolve_outcome(model);

    // Outcome-aware border: winner crowned, loser dimmed.
    let border_style = match outcome {
        Some(OutcomeBanner::Victory) | Some(OutcomeBanner::LocalWin(_)) => {
            if opp_color == my_color {
                // Opponent won (bot won) → dimmed defeated card.
                theme.style(Role::Border).fg(RtColor::Rgb(0x2A, 0x31, 0x42))
            } else {
                // Opponent won in Pass & Play → amber crown
                theme.style(Role::Border).fg(RtColor::Rgb(0xF5, 0x9E, 0x0B))
            }
        }
        Some(OutcomeBanner::Defeat) => theme.style(Role::Border).fg(RtColor::Rgb(0x5C, 0x23, 0x28)),
        Some(OutcomeBanner::Draw) => theme.style(Role::Border).fg(RtColor::Rgb(0x47, 0x55, 0x69)),
        None => theme.style(Role::Border),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    block.render(area, buf);

    let material = b.material_lead(opp_color);
    let advantage = match material.cmp(&0) {
        std::cmp::Ordering::Greater => format!(" +{}", material / 100),
        std::cmp::Ordering::Less => format!(" {}", material / 100),
        std::cmp::Ordering::Equal => String::new(),
    };

    let thinking = if b.local_bot_active && b.bot_thinking && b.game_over.is_none() {
        " thinking..."
    } else {
        ""
    };

    // Row 0: name fills the left, the MM:SS clock is right-aligned in a fixed
    // 6-col column so it never clips at any terminal width.
    if inner.height >= 1 {
        let [name_area, clock_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(6)]).areas(inner);
        let name_line = Line::from(vec![Span::styled(
            format!(" {name}"),
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        )]);
        name_line.render(
            Rect {
                x: name_area.left(),
                y: inner.top(),
                width: name_area.width,
                height: 1,
            },
            buf,
        );
        let clock_len = clock.chars().count() as u16;
        let clock_x = clock_area
            .right()
            .saturating_sub(clock_len)
            .max(clock_area.left());
        Line::from(Span::styled(&clock, theme.style(Role::Accent))).render(
            Rect {
                x: clock_x,
                y: inner.top(),
                width: clock_len,
                height: 1,
            },
            buf,
        );
    }
    // Row 1: outcome tag + material / thinking (dimmed when defeated).
    if inner.height >= 2 {
        // Determine the opponent's outcome tag from OUR outcome banner.
        // If we lost (Defeat), the opponent won → they are the WINNER.
        // If we won (Victory), the opponent lost → DEFEATED.
        let (tag_text, tag_col) = match outcome {
            Some(OutcomeBanner::Victory) => (" DEFEATED ", RtColor::Rgb(0x6B, 0x72, 0x80)),
            Some(OutcomeBanner::Defeat) => {
                // Opponent won by checkmate — their card says WINNER, not CHECKMATED.
                (" WINNER ", RtColor::Rgb(0xF5, 0x9E, 0x0B))
            }
            Some(OutcomeBanner::Draw) => (" DRAW · ½ ", RtColor::Rgb(0x38, 0xBD, 0xF8)),
            Some(OutcomeBanner::LocalWin(_)) => {
                if opp_color == my_color {
                    (" WINNER ", RtColor::Rgb(0xF5, 0x9E, 0x0B))
                } else {
                    (" DEFEATED ", RtColor::Rgb(0x6B, 0x72, 0x80))
                }
            }
            None => ("", RtColor::Rgb(0x5B, 0x64, 0x78)),
        };
        let row = format!("{tag_text}{advantage}{thinking}");
        Line::from(Span::styled(
            row,
            theme
                .style(Role::Muted)
                .fg(tag_col)
                .add_modifier(Modifier::BOLD),
        ))
        .render(
            Rect {
                x: inner.left(),
                y: inner.top() + 1,
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }
}

fn render_promotion_card(buf: &mut Buffer, area: Rect, _model: &Model, theme: &UiPalette) {
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders};

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Accent))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            " Promote ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ));
    let inner = block.inner(area);
    block.render(area, buf);

    let hint = Line::from(vec![Span::styled(
        "  [Q] Queen  [R] Rook  [B] Bishop  [N] Knight ",
        theme.style(Role::Fg),
    )]);
    if inner.height >= 1 {
        hint.render(
            Rect {
                x: inner.left(),
                y: inner.top(),
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }
}

fn render_game_over_card(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use ratatui::style::{Color as RtColor, Modifier};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders};

    let my_color = model.board.my_color.unwrap_or(Color::White);
    let outcome = resolve_outcome(model).unwrap_or(OutcomeBanner::Draw);
    // Perspective-aware styling.
    let (border_color, title, pill, pill_fg, score) = match outcome {
        OutcomeBanner::Victory => (
            RtColor::Rgb(0x22, 0xC5, 0x5E),
            "victory",
            " YOU WIN ".to_string(),
            RtColor::Rgb(0x0D, 0x10, 0x17),
            outcome_score(outcome, my_color),
        ),
        OutcomeBanner::Defeat => (
            RtColor::Rgb(0xEF, 0x44, 0x44),
            "defeat",
            " YOU LOST ".to_string(),
            RtColor::Rgb(0xFF, 0xFF, 0xFF),
            outcome_score(outcome, my_color),
        ),
        OutcomeBanner::Draw => (
            RtColor::Rgb(0x38, 0xBD, 0xF8),
            "draw",
            " DRAW ".to_string(),
            RtColor::Rgb(0x0D, 0x10, 0x17),
            outcome_score(outcome, my_color),
        ),
        OutcomeBanner::LocalWin(c) => (
            RtColor::Rgb(0xF5, 0x9E, 0x0B),
            "finished",
            format!(
                " {} WINS ",
                if c == Color::White { "WHITE" } else { "BLACK" }
            ),
            RtColor::Rgb(0x0D, 0x10, 0x17),
            outcome_score(outcome, my_color),
        ),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::Border).fg(border_color))
        .title(Span::styled(
            format!(" {title} "),
            theme
                .style(Role::Border)
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ))
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    block.render(area, buf);

    // Row 0: solid inverted outcome pill + right-aligned score.
    if inner.height >= 1 {
        let pill_w = pill.chars().count() as u16;
        let pill_x = inner.left();
        Line::from(Span::styled(
            pill,
            theme
                .style(Role::Fg)
                .fg(pill_fg)
                .bg(border_color)
                .add_modifier(Modifier::BOLD),
        ))
        .render(
            Rect {
                x: pill_x,
                y: inner.top(),
                width: pill_w.min(inner.width),
                height: 1,
            },
            buf,
        );
        let score_len = score.chars().count() as u16;
        let score_x = inner.right().saturating_sub(score_len).max(inner.left());
        Line::from(Span::styled(
            score,
            theme
                .style(Role::Fg)
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ))
        .render(
            Rect {
                x: score_x,
                y: inner.top(),
                width: score_len,
                height: 1,
            },
            buf,
        );
    }
    // Row 1: muted detail line.
    if inner.height >= 2 {
        let detail = outcome_detail(model).unwrap_or_default();
        Line::from(Span::styled(detail.as_str(), theme.style(Role::Muted))).render(
            Rect {
                x: inner.left(),
                y: inner.top() + 1,
                width: detail.chars().count().min(inner.width as usize) as u16,
                height: 1,
            },
            buf,
        );
    }
    // Row 2: blank breathing row.
    // Row 3: action row with solid primary CTA pill + muted links (compact,
    // never clips at sidebar widths 26–34).
    if inner.height >= 4 {
        let rematch = "[r] Again";
        let links = "[m] Menu  [q] Quit";
        let rematch_len = rematch.chars().count() as u16;
        let rematch_x = inner.left();
        Line::from(Span::styled(
            rematch,
            theme
                .style(Role::Fg)
                .fg(RtColor::Rgb(0x0D, 0x10, 0x17))
                .bg(border_color)
                .add_modifier(Modifier::BOLD),
        ))
        .render(
            Rect {
                x: rematch_x,
                y: inner.top() + 3,
                width: rematch_len.min(inner.width),
                height: 1,
            },
            buf,
        );
        let links_len = links.chars().count() as u16;
        let links_x = inner.right().saturating_sub(links_len).max(inner.left());
        Line::from(Span::styled(links, theme.style(Role::Muted))).render(
            Rect {
                x: links_x,
                y: inner.top() + 3,
                width: links_len,
                height: 1,
            },
            buf,
        );
    }
}

fn render_you_card(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use ratatui::style::{Color as RtColor, Modifier};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, BorderType, Borders};

    let b = &model.board;
    let my_color = b.my_color.unwrap_or(Color::White);
    let clock_ms = match my_color {
        Color::White => b.clocks_white_ms,
        Color::Black => b.clocks_black_ms,
    };
    let clock = crate::view::status::format_clock(clock_ms);
    let outcome = resolve_outcome(model);

    // Outcome-aware border: winner crowned, loser dimmed.
    let you_won = matches!(outcome, Some(OutcomeBanner::Victory))
        || matches!(
            outcome,
            Some(OutcomeBanner::LocalWin(c)) if c == my_color
        );
    let border_style = match outcome {
        Some(OutcomeBanner::Victory) | Some(OutcomeBanner::LocalWin(_)) => {
            if you_won {
                // You won → emerald crown
                theme.style(Role::Border).fg(RtColor::Rgb(0x22, 0xC5, 0x5E))
            } else {
                // You lost in Pass & Play → dimmed
                theme.style(Role::Border).fg(RtColor::Rgb(0x2A, 0x31, 0x42))
            }
        }
        Some(OutcomeBanner::Defeat) => theme.style(Role::Border).fg(RtColor::Rgb(0x5C, 0x23, 0x28)),
        Some(OutcomeBanner::Draw) => theme.style(Role::Border).fg(RtColor::Rgb(0x47, 0x55, 0x69)),
        None => {
            let is_turn = b.my_turn() && b.game_over.is_none();
            if is_turn {
                theme.style(Role::Success)
            } else {
                theme.style(Role::Border)
            }
        }
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    block.render(area, buf);

    let material = b.material_lead(my_color);
    let advantage = match material.cmp(&0) {
        std::cmp::Ordering::Greater => format!(" +{}", material / 100),
        std::cmp::Ordering::Less => format!(" {}", material / 100),
        std::cmp::Ordering::Equal => String::new(),
    };

    let is_turn = b.my_turn() && b.game_over.is_none();
    let _turn_text = if is_turn {
        " ● your turn"
    } else if b.in_check && b.game_over.is_none() {
        "  CHECK"
    } else {
        ""
    };

    // Outcome tag on row 1 when game over.
    let outcome_tag = match outcome {
        Some(OutcomeBanner::Victory) => " WINNER ",
        Some(OutcomeBanner::Defeat) => {
            // Losing side: show the specific reason (checkmate / timeout / resignation).
            match outcome_reason(model).unwrap_or("Game over") {
                "Checkmate" => " CHECKMATED ",
                "Time out" => " TIME OUT ",
                "Resignation" => " RESIGNED ",
                _ => " DEFEATED ",
            }
        }
        Some(OutcomeBanner::Draw) => " DRAW · ½ ",
        Some(OutcomeBanner::LocalWin(c)) => {
            if c == my_color {
                " WINNER "
            } else {
                " DEFEATED "
            }
        }
        None => "",
    };
    let tag_col = match outcome {
        Some(OutcomeBanner::Victory) => RtColor::Rgb(0x22, 0xC5, 0x5E),
        Some(OutcomeBanner::Defeat) => RtColor::Rgb(0xEF, 0x44, 0x44),
        Some(OutcomeBanner::Draw) => RtColor::Rgb(0x38, 0xBD, 0xF8),
        Some(OutcomeBanner::LocalWin(c)) => {
            if c == my_color {
                RtColor::Rgb(0x22, 0xC5, 0x5E)
            } else {
                RtColor::Rgb(0x6B, 0x72, 0x80)
            }
        }
        None => RtColor::Rgb(0x5B, 0x64, 0x78),
    };

    let is_turn = b.my_turn() && b.game_over.is_none();
    let _turn_text = if is_turn {
        " ● your turn"
    } else if b.in_check && b.game_over.is_none() {
        "  CHECK"
    } else {
        ""
    };

    // Row 0: "you" fills the left, the MM:SS clock is right-aligned in a fixed
    // 6-col column so it never clips at any terminal width.
    if inner.height >= 1 {
        let [name_area, clock_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(6)]).areas(inner);
        let name_line = Line::from(vec![Span::styled(
            " you",
            theme.style(Role::Fg).add_modifier(Modifier::BOLD),
        )]);
        name_line.render(
            Rect {
                x: name_area.left(),
                y: inner.top(),
                width: name_area.width,
                height: 1,
            },
            buf,
        );
        let clock_len = clock.chars().count() as u16;
        let clock_x = clock_area
            .right()
            .saturating_sub(clock_len)
            .max(clock_area.left());
        Line::from(Span::styled(&clock, theme.style(Role::Accent))).render(
            Rect {
                x: clock_x,
                y: inner.top(),
                width: clock_len,
                height: 1,
            },
            buf,
        );
    }
    // Row 2: outcome tag / turn / check / material.
    if inner.height >= 2 {
        Line::from(Span::styled(
            format!("{outcome_tag}{_turn_text}{advantage}"),
            if is_turn {
                theme.style(Role::Success).add_modifier(Modifier::BOLD)
            } else if b.in_check && b.game_over.is_none() {
                theme.style(Role::Error).add_modifier(Modifier::BOLD)
            } else if !outcome_tag.is_empty() {
                theme
                    .style(Role::Muted)
                    .fg(tag_col)
                    .add_modifier(Modifier::BOLD)
            } else {
                theme.style(Role::Muted)
            },
        ))
        .render(
            Rect {
                x: inner.left(),
                y: inner.top() + 1,
                width: inner.width,
                height: 1,
            },
            buf,
        );
    }
}

fn render_connect(buf: &mut Buffer, area: Rect, model: &Model, theme: &UiPalette) {
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Paragraph, Widget};

    let inner = crate::ui::widgets::frame(buf, area, Some("connect"), theme.style(Role::Accent));
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("server: {}", model.config.server_url),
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
    let text: ratatui::text::Text = lines.into_iter().collect();
    Paragraph::new(text).render(inner, buf);
}

/// The rect of the left board panel (outer, including its rounded frame).
/// The panel is one row shorter than the terminal so the dedicated footer
/// row never overlaps the board's bottom border.
pub fn board_panel_rect(area: Rect, _model: &Model) -> Rect {
    let sidebar_w = sidebar_width(area.width);
    let height = area.height.saturating_sub(1);
    let [board_pane, _sidebar] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(sidebar_w)])
            .spacing(1)
            .areas(Rect {
                x: area.left(),
                y: area.top(),
                width: area.width,
                height,
            });
    board_pane
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColorChoice, Config, PieceStyle, UrlSource};
    use crate::model::{ConnStatus, GameOverModel, Model, Screen};
    use crate::ui::theme::UiPalette;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn checkmate_model() -> Model {
        let mut model = Model::new(Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: String::new(),
            url_source: UrlSource::Default,
            ascii: false,
            color: ColorChoice::Never,
            piece_style: PieceStyle::Pixel,
            version: "0.1.0".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            engine: None,
        });
        model.screen = Screen::Match;
        model.conn = ConnStatus::Offline;
        model.board.my_color = Some(Color::White);
        model.board.side_to_move = Color::White;
        model.board.opponent_name = "Easy".to_string();
        model.board.opponent_is_bot = true;
        model.board.local_bot_active = true;
        model.board.clocks_white_ms = 180_000; // 03:00
        model.board.clocks_black_ms = 179_000; // 02:59
        model.board.move_history = vec!["e4".into(), "e5".into(), "Qh4#".into()];
        model.board.game_over = Some(GameOverModel {
            result: "black_win".into(),
            reason: "checkmate".into(),
            final_move: Some("Qh4#".into()),
        });
        model
    }

    fn render(model: &Model, w: u16, h: u16) -> Buffer {
        let rect = Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
        let backend = TestBackend::new(w, h);
        let mut buf = backend.buffer().clone();
        let theme = UiPalette::mono();
        super::render(&mut buf, rect, model, &theme, 0);
        buf
    }

    fn buf_text(buf: &Buffer) -> String {
        let area = buf.area();
        (0..area.height)
            .flat_map(|y| (0..area.width).map(move |x| buf[(x, y)].symbol().to_string()))
            .collect()
    }

    #[test]
    fn game_over_no_clipping_at_100x36() {
        let model = checkmate_model();
        let buf = render(&model, 100, 36);
        let text = buf_text(&buf);
        assert!(text.contains("03:00"), "full white clock missing: {text}");
        assert!(text.contains("02:59"), "full black clock missing: {text}");
        assert!(text.contains("q quit"), "quit action missing: {text}");
        assert!(text.contains("moves"), "moves card missing: {text}");
        assert!(text.contains("offline"), "offline missing: {text}");
        assert!(
            !text.contains("disconnected"),
            "disconnected must not appear offline: {text}"
        );
        // Post-game footer replaces in-play hints.
        assert!(
            text.contains("r again"),
            "post-game footer missing r again: {text}"
        );
        assert!(
            text.contains("q quit"),
            "post-game footer missing q quit: {text}"
        );
        assert!(
            !text.contains("u undo"),
            "post-game footer should not show u undo: {text}"
        );
        assert!(
            !text.contains("^R resign"),
            "post-game footer should not show ^R resign: {text}"
        );
    }

    #[test]
    fn game_over_no_clipping_at_130x42() {
        let model = checkmate_model();
        let buf = render(&model, 130, 42);
        let text = buf_text(&buf);
        assert!(text.contains("03:00"));
        assert!(text.contains("02:59"));
        assert!(text.contains("q quit"));
        assert!(text.contains("moves"));
        assert!(text.contains("offline"));
        assert!(!text.contains("disconnected"));
        assert!(text.contains("r again"), "post-game footer missing r again");
        assert!(
            !text.contains("u undo"),
            "post-game footer should not show u undo"
        );
        assert!(
            !text.contains("^R resign"),
            "post-game footer should not show ^R resign"
        );
    }
}
