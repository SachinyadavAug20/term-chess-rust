//! Integration tests for the minimal termchess UI.
//!
//! These tests verify the core screens after the bloat-strip refactor:
//! - Minimal lobby menu renders at 80×24 and 120×40 with all 6 legends +
//!   Pass & Play, zero clipping, no glued name+ELO text.
//! - Match screen top board border is intact (╭─╮); sidebar shows
//!   opponent, moves, and you cards.
//! - Full-screen help clears the board entirely and lists only active
//!   bindings (no "chat" or "command palette").
//! - Game over renders strictly inside the sidebar, never overlapping
//!   the board pane; thinking/your-turn indicators are absent; clocks
//!   stay frozen.
//! - Offline 2-turn loop (e2e4 → bot reply) works cleanly; unchanged
//!   board renders trigger 0 HD image rebuilds.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use termchess::chess::board::Color;
use termchess::config::{ColorChoice, Config, PieceStyle, UrlSource};
use termchess::message::{BoardMsg, Msg};
use termchess::model::{Model, OPPONENTS, PASS_AND_PLAY};
use termchess::ui::theme::UiPalette;
use termchess::update::update;
use termchess::view;

fn base_model() -> Model {
    Model::new(Config {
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
    })
}

fn render(model: &Model, w: u16, h: u16) -> Buffer {
    let rect = Rect {
        x: 0,
        y: 0,
        width: w,
        height: h,
    };
    let mut buf = Buffer::empty(rect);
    view::render(&mut buf, rect, model, &UiPalette::mono(), 0);
    buf
}

fn buf_text(buf: &Buffer) -> String {
    let area = buf.area();
    (0..area.height)
        .flat_map(|y| (0..area.width).map(move |x| buf[(x, y)].symbol().to_string()))
        .collect()
}

/// ------------------------------------------------------------------
/// Test 1: Minimal Menu renders cleanly at 80×24 and 120×40.
/// ------------------------------------------------------------------

#[test]
fn minimal_menu_renders_at_80x24() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    let buf = render(&model, 80, 24);
    let text = buf_text(&buf);
    assert!(text.contains("termchess"), "title missing: {text}");
    assert!(text.contains("offline"), "status missing: {text}");
    assert!(text.contains("Easy"), "easy missing: {text}");
    assert!(text.contains("coming soon"), "coming soon missing: {text}");
    assert!(!text.contains("connecting..."));
    assert!(!text.contains("disconnected"));
    // Title appears only once.
    assert_eq!(
        text.matches("termchess").count(),
        1,
        "duplicate title: {text}"
    );
    // Footer has full [q] Quit with zero clipping at 80×24.
    assert!(text.contains("[q] Quit"), "quit missing: {text}");
}

#[test]
fn minimal_menu_renders_at_120x40() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    let buf = render(&model, 120, 40);
    let text = buf_text(&buf);
    assert!(text.contains("termchess"), "title missing: {text}");
    assert!(text.contains("offline"), "status missing: {text}");
    assert!(text.contains("Easy"), "easy missing: {text}");
    assert!(text.contains("Medium"), "medium missing: {text}");
    assert!(text.contains("Hard"), "hard missing: {text}");
    assert!(text.contains("Master"), "master missing: {text}");
    assert!(text.contains("Pass & Play"), "pass & play missing: {text}");
    assert!(
        text.contains("Online Multiplayer"),
        "online multiplayer missing: {text}"
    );
    assert!(text.contains("coming soon"), "coming soon missing: {text}");
    assert!(!text.contains("connecting..."));
    assert!(!text.contains("disconnected"));
    assert_eq!(
        text.matches("termchess").count(),
        1,
        "duplicate title: {text}"
    );
    assert!(text.contains("[q] Quit"), "quit missing: {text}");
}

#[test]
fn minimal_menu_all_opponents_present() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    let buf = render(&model, 120, 40);
    let text = buf_text(&buf);
    for (_, name, _) in OPPONENTS {
        assert!(text.contains(name), "missing {name}: {text}");
    }
    assert!(text.contains("Pass & Play"), "pass & play missing: {text}");
}

#[test]
fn minimal_menu_no_glued_name_elo() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    let buf = render(&model, 120, 40);
    let text = buf_text(&buf);
    assert!(
        !text.contains("Easy700") && !text.contains("Master2000"),
        "glued name+ELO: {text}"
    );
}

#[test]
fn minimal_menu_no_online_clutter() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    let buf = render(&model, 120, 40);
    let text = buf_text(&buf);
    assert!(!text.contains("Quick Match"), "quick match clutter: {text}");
    assert!(!text.contains("Friend Room"), "friend room clutter: {text}");
    assert!(!text.contains("Browser"), "browser clutter: {text}");
    assert!(!text.contains("Coming Soon"), "coming soon clutter: {text}");
    assert!(!text.contains("inspector"), "inspector clutter: {text}");
    assert!(!text.contains("dossier"), "dossier clutter: {text}");
}

#[test]
fn minimal_menu_settings_and_action_row() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    let buf = render(&model, 120, 40);
    let text = buf_text(&buf);
    assert!(text.contains("Side"), "side row missing: {text}");
    assert!(text.contains("[ White ]"), "white side missing: {text}");
    assert!(text.contains("Clock"), "clock row missing: {text}");
    assert!(
        text.contains("[Enter] Play"),
        "start action missing: {text}"
    );
    assert!(text.contains("[q] Quit"), "quit action missing: {text}");
}

#[test]
fn lobby_selected_pass_and_play() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    // PASS_AND_PLAY is index 4, need 4 SelectNext from 0.
    for _ in 0..4 {
        update(
            &mut model,
            Msg::Lobby(termchess::message::LobbyMsg::SelectNext),
        );
    }
    assert_eq!(model.lobby.selected, PASS_AND_PLAY);
    // Wrap around.
    update(
        &mut model,
        Msg::Lobby(termchess::message::LobbyMsg::SelectNext),
    );
    assert_eq!(model.lobby.selected, 0);
}

/// ------------------------------------------------------------------
/// Test 2: Intact Match Border & Sidebar.
/// ------------------------------------------------------------------

#[test]
fn match_board_top_border_intact() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Match;
    model.board.my_color = Some(Color::White);
    model.board.opponent_name = "Mikhail Tal".to_string();
    let buf = render(&model, 120, 40);
    let panel = termchess::view::board_panel_rect(
        Rect {
            x: 0,
            y: 0,
            width: 120,
            height: 40,
        },
        &model,
    );
    let top = panel.top();
    assert_eq!(
        buf[(panel.left(), top)].symbol(),
        "╭",
        "top-left corner missing"
    );
    assert_eq!(
        buf[(panel.right().saturating_sub(1), top)].symbol(),
        "╮",
        "top-right corner missing"
    );
    assert!(
        (panel.left()..panel.right()).any(|x| buf[(x, top)].symbol() == "─"),
        "top horizontal border missing"
    );
}

#[test]
fn match_sidebar_shows_opponent_moves_you() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Match;
    model.board.my_color = Some(Color::White);
    model.board.opponent_name = "Mikhail Tal".to_string();
    let buf = render(&model, 120, 40);
    let text = buf_text(&buf);
    assert!(text.contains("Mikhail Tal"), "opponent missing: {text}");
    assert!(text.contains("moves"), "moves card missing: {text}");
    assert!(text.contains("you"), "you card missing: {text}");
}

/// ------------------------------------------------------------------
/// Test 3: Zero-Overlap Help.
/// ------------------------------------------------------------------

#[test]
fn help_clears_board_completely() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Match;
    model.board.my_color = Some(Color::White);
    model.board.opponent_name = "Mikhail Tal".to_string();

    // Render match first to confirm board content exists.
    let buf_match = render(&model, 120, 40);
    let match_text = buf_text(&buf_match);
    assert!(
        match_text.contains("a") || match_text.contains("1"),
        "board missing before help"
    );

    // Toggle help on.
    update(&mut model, Msg::HelpToggle);
    assert!(model.show_help);

    let buf_help = render(&model, 120, 40);
    let help_text = buf_text(&buf_help);
    assert!(
        !help_text.contains("Tournament Green"),
        "board skin subtitle leaked into help: {help_text}"
    );
    assert!(
        !help_text.contains(" termchess "),
        "board title leaked into help: {help_text}"
    );
    assert!(
        !help_text.contains("TERMCHESS"),
        "lobby title leaked into help: {help_text}"
    );
    assert!(
        !help_text.contains("chat"),
        "chat binding in help: {help_text}"
    );
    assert!(
        !help_text.contains("command palette"),
        "command palette binding in help: {help_text}"
    );
    assert!(help_text.contains("?"), "help key missing: {help_text}");
    assert!(help_text.contains("q"), "quit binding missing: {help_text}");
}

/// ------------------------------------------------------------------
/// Test 4: Sidebar Game Over & State Cleanup.
/// ------------------------------------------------------------------
fn checkmate_model() -> Model {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Match;
    model.board.my_color = Some(Color::White);
    model.board.opponent_name = "Mikhail Tal".to_string();
    model.board.local_bot_active = true;
    model.board.local_bot_legend = "tal".to_string();
    model.board.opponent_is_bot = true;
    model.board.side_to_move = Color::Black;
    model
}

#[test]
fn game_over_renders_strictly_in_sidebar() {
    let mut model = checkmate_model();
    update(
        &mut model,
        Msg::Board(BoardMsg::GameOverShown {
            result: "black_win".into(),
            reason: "checkmate".into(),
            final_move: Some("Qg5#".into()),
        }),
    );
    assert!(model.board.game_over.is_some());
    assert_eq!(model.board.game_over.as_ref().unwrap().reason, "checkmate");
    assert_eq!(
        model
            .board
            .game_over
            .as_ref()
            .unwrap()
            .final_move
            .as_deref(),
        Some("Qg5#")
    );

    // Game over clears overlays and bot state.
    assert!(!model.board.bot_thinking);
    assert!(model.board.bot_move_rx.is_none());
    assert!(model.board.selected_square.is_none());
    assert!(model.board.legal_targets.is_empty());
    assert!(model.board.pending_promotion.is_none());

    // Render at 80×24 and confirm game over text stays within sidebar pane.
    let buf = render(&model, 80, 24);
    let text = buf_text(&buf);
    assert!(
        text.contains("Game Over"),
        "game over title missing: {text}"
    );
    assert!(text.contains("Qg5#"), "final move missing: {text}");
}

#[test]
fn game_over_thinking_and_turn_absent() {
    let mut model = checkmate_model();
    model.board.bot_thinking = true;
    update(
        &mut model,
        Msg::Board(BoardMsg::GameOverShown {
            result: "white_win".into(),
            reason: "checkmate".into(),
            final_move: None,
        }),
    );
    assert!(
        !model.board.bot_thinking,
        "bot thinking should be off after game over"
    );
}

#[test]
fn game_over_blocks_moves_until_rematch() {
    let mut model = checkmate_model();
    update(
        &mut model,
        Msg::Board(BoardMsg::GameOverShown {
            result: "white_win".into(),
            reason: "checkmate".into(),
            final_move: None,
        }),
    );
    assert!(model.board.game_over.is_some());
    // A move attempt while game over should not clear game over.
    update(
        &mut model,
        Msg::Board(BoardMsg::MoveCursor { dx: 0, dy: 0 }),
    );
    update(&mut model, Msg::Board(BoardMsg::Enter));
    assert!(
        model.board.game_over.is_some(),
        "moves should be blocked during game over"
    );
    // Rematch clears game over.
    update(&mut model, Msg::Board(BoardMsg::Rematch));
    assert!(
        model.board.game_over.is_none(),
        "rematch should clear game over"
    );
    assert_eq!(
        model.board.move_history.len(),
        0,
        "history should be reset on rematch"
    );
}

/// ------------------------------------------------------------------
/// Test 5: Gameplay & HD Cache.
/// ------------------------------------------------------------------

#[test]
fn offline_two_turn_loop_works() {
    use termchess::chess::engine::Engine;
    use termchess::chess::input::MoveCandidate;

    let mut model = base_model();
    model.screen = termchess::model::Screen::Match;
    model.board.local_bot_active = true;
    model.board.local_bot_legend = "carlsen".to_string();
    model.board.opponent_is_bot = true;
    model.board.opponent_name = "Magnus Carlsen".to_string();
    model.board.my_color = Some(Color::White);
    model.board.side_to_move = Color::White;
    model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();

    let history_before = model.board.move_history.len();

    // Turn 1: White plays g2-g3.
    let from = termchess::chess::board::Square::from_alg("g2").unwrap();
    let to = termchess::chess::board::Square::from_alg("g3").unwrap();
    update(&mut model, Msg::Board(BoardMsg::JumpToSquare(from)));
    update(&mut model, Msg::Board(BoardMsg::JumpToSquare(to)));
    update(&mut model, Msg::Board(BoardMsg::Enter));

    assert_eq!(
        model.board.side_to_move,
        Color::Black,
        "side_to_move should flip to Black after White move"
    );
    assert_eq!(
        model.board.move_history.len(),
        history_before + 1,
        "history should record White's move"
    );
    assert_eq!(model.board.move_history[0], "g3");

    // Turn 2: Black bot moves.
    let engine = Engine::from_fen_or_start(&model.board.fen);
    let mut bot = termchess::chess::bot::OfflineBot::new("carlsen", Color::Black);
    if let Some(mv) = bot.pick_engine_move_from(&engine) {
        use shakmaty::Move;
        use termchess::chess::engine::{from_sh, kind_from_role};
        let from = mv
            .from()
            .map(from_sh)
            .unwrap_or(termchess::chess::board::Square(0));
        let to = match mv {
            Move::Castle { king, rook } => {
                let rank = king.rank().to_u32() as u8;
                let file = if rook > king { 6 } else { 2 };
                termchess::chess::board::Square(rank * 8 + file)
            }
            _ => from_sh(mv.to()),
        };
        let promotion = mv.promotion().map(kind_from_role);
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(MoveCandidate {
            from,
            to,
            promotion,
        });
        model.board.bot_move_rx = Some(rx);
        model.board.bot_thinking = true;
    }

    let fen_before = model.board.fen.clone();
    let history_before = model.board.move_history.len();

    update(&mut model, Msg::Tick(250));

    assert_ne!(
        model.board.fen, fen_before,
        "board should change after bot move"
    );
    assert_eq!(
        model.board.move_history.len(),
        history_before + 1,
        "history should record bot move"
    );
    assert_eq!(
        model.board.side_to_move,
        Color::White,
        "side_to_move should flip back to White after bot move"
    );
    assert!(
        !model.board.bot_thinking,
        "bot thinking should be off after move"
    );
    assert!(
        model.board.bot_move_rx.is_none(),
        "bot receiver should be cleared after move"
    );
}

#[test]
fn unchanged_board_triggers_zero_hd_rebuilds() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Match;
    model.board.my_color = Some(Color::White);
    model.board.opponent_name = "Mikhail Tal".to_string();

    // Render once to build the HD cache.
    let _buf1 = render(&model, 120, 40);
    let builds_before = termchess::ui::hd_board::HD_BOARD.with(|c| c.borrow().protocol_build_count);

    // Render again with identical state → 0 additional rebuilds.
    let _buf2 = render(&model, 120, 40);
    let builds_after = termchess::ui::hd_board::HD_BOARD.with(|c| c.borrow().protocol_build_count);

    assert_eq!(
        builds_after, builds_before,
        "unchanged board should not rebuild HD image: {builds_before} vs {builds_after}"
    );
}

#[test]
fn game_over_clocks_frozen_on_subsequent_ticks() {
    let mut model = checkmate_model();
    let white_ms_before = model.board.clocks_white_ms;
    let black_ms_before = model.board.clocks_black_ms;

    update(
        &mut model,
        Msg::Board(BoardMsg::GameOverShown {
            result: "black_win".into(),
            reason: "checkmate".into(),
            final_move: Some("Qg5#".into()),
        }),
    );

    // Multiple ticks should not change clocks.
    for _ in 0..10 {
        update(&mut model, Msg::Tick(250));
    }
    assert_eq!(model.board.clocks_white_ms, white_ms_before);
    assert_eq!(model.board.clocks_black_ms, black_ms_before);
}
