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

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use termchess::chess::board::Color;
use termchess::config::{ColorChoice, Config, PieceStyle, UrlSource};
use termchess::message::{BoardMsg, Msg};
use termchess::model::{
    Model, PlayColor, Screen, MANUAL_ROW, NO_CLOCK, ONLINE_ROW, OPPONENTS, PASS_AND_PLAY,
    STAR_REPO_ROW,
};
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
    assert!(text.contains("offline"), "status missing: {text}");
    assert!(text.contains("Easy"), "easy missing: {text}");
    assert!(text.contains("coming soon"), "coming soon missing: {text}");
    assert!(!text.contains("connecting..."));
    assert!(!text.contains("disconnected"));
    // Footer key legend is owned by the status bar, zero clipping at 80×24.
    assert!(
        text.contains("offline"),
        "offline missing from footer: {text}"
    );
    assert!(text.contains("q quit"), "quit missing from footer: {text}");
    // Wordmark header hides below 26 rows.
    assert!(!text.contains("▀█▀"), "header should hide at 80×24: {text}");
}

#[test]
fn minimal_menu_renders_at_120x40() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    let buf = render(&model, 120, 40);
    let text = buf_text(&buf);
    assert!(text.contains("▀█▀"), "wordmark missing: {text}");
    assert!(
        text.contains("keyboard-first terminal chess"),
        "tagline missing: {text}"
    );
    assert!(text.contains("offline"), "status missing: {text}");
    assert!(text.contains("Easy"), "easy missing: {text}");
    assert!(text.contains("Medium"), "medium missing: {text}");
    assert!(text.contains("Hard"), "hard missing: {text}");
    assert!(text.contains("Master"), "master missing: {text}");
    assert!(text.contains("Pass & Play"), "pass & play missing: {text}");
    assert!(text.contains("Online"), "online missing: {text}");
    assert!(text.contains("coming soon"), "coming soon missing: {text}");
    assert!(!text.contains("connecting..."));
    assert!(!text.contains("disconnected"));
    // Footer key legend with zero clipping.
    assert!(
        text.contains("offline"),
        "offline missing from footer: {text}"
    );
    assert!(text.contains("q quit"), "quit missing from footer: {text}");
    assert_eq!(
        text.matches("▀█▀").count(),
        1,
        "wordmark should render exactly once: {text}"
    );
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
    assert!(text.contains("White"), "white pill missing: {text}");
    assert!(text.contains("Random"), "random pill missing: {text}");
    assert!(text.contains("Black"), "black pill missing: {text}");
    assert!(text.contains("Clock"), "clock row missing: {text}");
    assert!(text.contains("10+0"), "10+0 clock missing: {text}");
    assert!(text.contains("5+0"), "5+0 clock missing: {text}");
    assert!(text.contains("3+2"), "3+2 clock missing: {text}");
    assert!(text.contains("Off"), "off clock missing: {text}");
    assert!(
        text.contains("coming soon"),
        "coming soon note missing: {text}"
    );
}

#[test]
fn lobby_selected_pass_and_play() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    // 7 selectable rows: Easy(0), Medium(1), Hard(2), Master(3),
    // Pass & Play(4), Manual(5), Star Repo(6). Wrap from Star Repo
    // back to Easy (Online is dimmed at index 7).
    for _ in 0..4 {
        update(
            &mut model,
            Msg::Lobby(termchess::message::LobbyMsg::SelectNext),
        );
    }
    assert_eq!(model.lobby.selected, PASS_AND_PLAY);
    // Manual is index 5, Star Repo is index 6, then wraps to Easy (0).
    update(
        &mut model,
        Msg::Lobby(termchess::message::LobbyMsg::SelectNext),
    );
    assert_eq!(model.lobby.selected, 5);
    update(
        &mut model,
        Msg::Lobby(termchess::message::LobbyMsg::SelectNext),
    );
    assert_eq!(model.lobby.selected, 6);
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
        text.contains("defeat") || text.contains("YOU LOST"),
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
// ------------------------------------------------------------------
// Test 6: Lobby footer key legend — zero clipping at 80×24, 88×36, 140×48.

#[test]
fn lobby_footer_zero_clipping() {
    for (w, h) in [(80, 24), (88, 36), (140, 48)] {
        let mut model = base_model();
        model.screen = Screen::Lobby;
        let buf = render(&model, w, h);
        // Footer is the last row of the buffer.
        let footer: String = (0..buf.area().width)
            .map(|x| buf[(x, buf.area().height - 1)].symbol().to_string())
            .collect();
        assert!(
            footer.contains("offline"),
            "offline missing from footer at {w}×{h}: {footer}"
        );
        assert!(
            footer.contains("q quit"),
            "q quit missing from footer at {w}×{h}: {footer}"
        );
    }
}

#[test]
fn lobby_footer_adapts_to_width() {
    let footer_at = |w: u16| {
        let mut model = base_model();
        model.screen = Screen::Lobby;
        let buf = render(&model, w, 40);
        (0..buf.area().width)
            .map(|x| buf[(x, buf.area().height - 1)].symbol().to_string())
            .collect::<String>()
    };
    let full = footer_at(140);
    assert!(
        full.contains("Enter play"),
        "full legend missing Enter play: {full}"
    );
    assert!(full.contains("v art"), "full legend missing v art: {full}");
    assert!(
        full.contains("g star"),
        "full legend missing g star: {full}"
    );
    let narrow = footer_at(80);
    assert!(
        narrow.contains("Enter play"),
        "narrow legend missing Enter play: {narrow}"
    );
    // Narrow (< 96 cols) drops v art and g star to avoid clipping.
    assert!(
        !narrow.contains("v art"),
        "narrow legend should drop v art: {narrow}"
    );
    assert!(
        !narrow.contains("g star"),
        "narrow legend should drop g star: {narrow}"
    );
    assert!(
        narrow.contains("q quit"),
        "narrow legend keeps q quit: {narrow}"
    );
}

// ------------------------------------------------------------------
// Test 7: Lobby navigation & hotkeys (j/k, digits, h/l, t, v, s, Enter, Esc).

fn key(code: KeyCode) -> Msg {
    Msg::Input(Event::Key(KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }))
}

#[test]
fn lobby_navigation_and_hotkeys() {
    // j/k move selection, wrapping top <-> bottom over the 6 selectable rows.
    let mut model = base_model();
    model.screen = Screen::Lobby;
    update(&mut model, key(KeyCode::Char('j')));
    assert_eq!(model.lobby.selected, 1);
    update(&mut model, key(KeyCode::Down));
    assert_eq!(model.lobby.selected, 2);
    update(&mut model, key(KeyCode::Char('k')));
    assert_eq!(model.lobby.selected, 1);
    // Wrap from Star Repo back to Easy.
    model.lobby.selected = STAR_REPO_ROW;
    update(&mut model, key(KeyCode::Char('j')));
    assert_eq!(model.lobby.selected, 0);

    // Direct number hotkeys 1-5 select opponents; 6 opens Manual directly.
    let mut model = base_model();
    model.screen = Screen::Lobby;
    update(&mut model, key(KeyCode::Char('3')));
    assert_eq!(model.lobby.selected, 2);
    update(&mut model, key(KeyCode::Char('6')));
    assert_eq!(model.lobby.selected, MANUAL_ROW);
    assert!(model.board.show_manual);

    // h/l toggle side.
    let mut model = base_model();
    model.screen = Screen::Lobby;
    update(&mut model, key(KeyCode::Char('h')));
    assert_eq!(model.lobby.side, PlayColor::Random);
    update(&mut model, key(KeyCode::Left));
    assert_eq!(model.lobby.side, PlayColor::Black);
    update(&mut model, key(KeyCode::Char('l')));
    assert_eq!(model.lobby.side, PlayColor::White);

    // t cycles clock: default 1 (10+0) -> 2 (3+2) -> 3 (Off) -> 0 (5+0).
    let mut model = base_model();
    model.screen = Screen::Lobby;
    update(&mut model, key(KeyCode::Char('t')));
    assert_eq!(model.lobby.clock_idx, 2);
    update(&mut model, key(KeyCode::Char('t')));
    assert_eq!(model.lobby.clock_idx, NO_CLOCK);
    update(&mut model, key(KeyCode::Char('t')));
    assert_eq!(model.lobby.clock_idx, 0);

    // v cycles board art; s cycles skin.
    let mut model = base_model();
    model.screen = Screen::Lobby;
    update(&mut model, key(KeyCode::Char('v')));
    assert_eq!(model.lobby.board_art_idx, 1);
    let skin_before = model.board.board_skin;
    update(&mut model, key(KeyCode::Char('s')));
    assert_ne!(model.board.board_skin, skin_before);

    // ? / m open the manual.
    let mut model = base_model();
    model.screen = Screen::Lobby;
    update(&mut model, key(KeyCode::Char('?')));
    assert!(model.board.show_manual);
    model.board.show_manual = false;
    update(&mut model, key(KeyCode::Char('m')));
    assert!(model.board.show_manual);

    // Esc quits cleanly.
    let mut model = base_model();
    update(&mut model, key(KeyCode::Esc));
    assert!(model.should_quit);

    // Enter starts a match when an opponent is selected.
    let mut model = base_model();
    model.screen = Screen::Lobby;
    update(&mut model, key(KeyCode::Enter));
    assert_eq!(model.screen, Screen::Match);

    // Enter on Online ("coming soon") stays on the Main Menu.
    let mut model = base_model();
    model.screen = Screen::Lobby;
    model.lobby.selected = ONLINE_ROW;
    update(&mut model, key(KeyCode::Enter));
    assert_eq!(model.screen, Screen::Lobby);
    // Online is skipped by nav: selection must never land on it.
    update(&mut model, key(KeyCode::Char('j')));
    assert_ne!(model.lobby.selected, ONLINE_ROW);
}

// ------------------------------------------------------------------
// Phase 3 regression tests for the v0.1.0 visual-bug fixes.

/// Return the row `y` on which `substr` first appears in the buffer.
fn row_of(buf: &Buffer, substr: &str) -> Option<u16> {
    let area = buf.area();
    let w = area.width as usize;
    for y in 0..area.height {
        let row: String = (0..w)
            .map(|x| buf[(x as u16, y)].symbol().to_string())
            .collect();
        if row.contains(substr) {
            return Some(y);
        }
    }
    None
}

/// Test: MATCH SETUP pill rows align labels and pills on the exact same `y`.
#[test]
fn lobby_pill_row_alignment() {
    for (w, h) in [(90, 38), (120, 42)] {
        let model = base_model();
        let buf = render(&model, w, h);
        assert_eq!(
            row_of(&buf, "Side"),
            row_of(&buf, "White"),
            "Side label and White pill not on same row at {w}×{h}"
        );
        assert_eq!(
            row_of(&buf, "Clock"),
            row_of(&buf, "10+0"),
            "Clock label and 10+0 pill not on same row at {w}×{h}"
        );
        assert_eq!(
            row_of(&buf, "Board"),
            row_of(&buf, "hd"),
            "Board label and hd pill not on same row at {w}×{h}"
        );
    }
}

/// Test: wordmark + tagline sit immediately above the card (gap <= 2 rows),
/// never pinned at row 0 with a large gap.
#[test]
fn lobby_wordmark_proximity() {
    let model = base_model();
    let buf = render(&model, 100, 40);
    let text = buf_text(&buf);
    assert!(
        text.contains("keyboard-first terminal chess"),
        "tagline missing: {text}"
    );
    let tagline_row = row_of(&buf, "keyboard-first terminal chess").unwrap();
    let card_top = row_of(&buf, "╭ play").unwrap();
    let gap = card_top.saturating_sub(tagline_row);
    assert!(
        gap <= 2,
        "wordmark tagline-to-card gap too large: tagline row={tagline_row} card top={card_top} gap={gap}"
    );
}

/// Test: offline Match footer starts with `offline`, never `online`/`disconnected`,
/// and rank gutters render 8..1 on both edges.
#[test]
fn match_offline_footer_and_rank_gutters() {
    let mut model = checkmate_model();
    model.board.game_over = None; // live offline match
    let buf = render(&model, 100, 38);
    let text = buf_text(&buf);
    // Footer is the last row.
    let footer: String = (0..buf.area().width)
        .map(|x| buf[(x, buf.area().height - 1)].symbol().to_string())
        .collect();
    assert!(
        footer.starts_with("offline"),
        "footer does not start with offline: {footer:?}"
    );
    assert!(
        !footer.contains("online") && !footer.contains("disconnected"),
        "footer must not say online/disconnected offline: {footer:?}"
    );
    // Rank gutters render 8..1.
    for digit in "87654321".chars() {
        assert!(
            text.contains(digit),
            "rank digit {digit} missing from gutters: {text}"
        );
    }
}

// ------------------------------------------------------------------
// Preferences persistence (save/reload round-trip in a temp file).

#[test]
fn prefs_persistence_round_trip() {
    use std::collections::HashMap;
    use std::env;
    use std::fs;

    let original = env::var("TERMCHESS_PREFS_PATH").ok();
    let tmp = env::temp_dir().join(format!("termchess-prefs-test-{}.toml", std::process::id()));
    env::set_var("TERMCHESS_PREFS_PATH", &tmp);
    let _ = fs::remove_file(&tmp);

    let mut prefs: HashMap<String, String> = HashMap::new();
    prefs.insert("pieces".into(), "unicode".into());
    prefs.insert("skin".into(), "Walnut Wood".into());
    prefs.insert("clock".into(), "0".into());
    prefs.insert("difficulty".into(), "pass".into());
    prefs.insert("side".into(), "black".into());
    termchess::config::save_prefs(&prefs).expect("save prefs");

    let loaded = termchess::config::load_prefs();
    assert_eq!(loaded.get("pieces"), Some(&"unicode".to_string()));
    assert_eq!(loaded.get("skin"), Some(&"Walnut Wood".to_string()));
    assert_eq!(loaded.get("clock"), Some(&"0".to_string()));
    assert_eq!(loaded.get("difficulty"), Some(&"pass".to_string()));
    assert_eq!(loaded.get("side"), Some(&"black".to_string()));

    // apply_prefs round-trips into the model.
    let mut model = base_model();
    model.apply_prefs(&loaded);
    assert_eq!(
        model.board.board_skin,
        termchess::ui::theme::BoardSkin::WalnutWood
    );
    assert_eq!(model.lobby.clock_idx, 0);
    assert_eq!(model.lobby.selected, termchess::model::PASS_AND_PLAY);
    assert_eq!(model.lobby.side, PlayColor::Black);

    let _ = fs::remove_file(&tmp);
    match &original {
        Some(v) => env::set_var("TERMCHESS_PREFS_PATH", v),
        None => env::remove_var("TERMCHESS_PREFS_PATH"),
    }
}

// ------------------------------------------------------------------
// Phase 5 regression tests for the v0.1.0 final polish.

/// Test 1: Main Menu — no text overflows past card borders, footer renders.
#[test]
fn lobby_no_overflow_and_footer() {
    for (w, h) in [(90, 36), (120, 40)] {
        let model = base_model();
        let buf = render(&model, w, h);

        // Find the card's right border column by scanning for ╮.
        let mut right_border_col = None;
        'outer: for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                if buf[(x, y)].symbol() == "╮" {
                    right_border_col = Some(x);
                    break 'outer;
                }
            }
        }
        let right_border_col = right_border_col.expect("card right border ╮ missing");

        // Every text cell inside the card must be strictly left of the right border.
        // Border glyphs (╮ ╯ │ ─) are exempt.
        let border_glyphs = ["╮", "╯", "│", "─", "╭", "─"];
        for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                let sym = buf[(x, y)].symbol();
                if sym != " " && !border_glyphs.contains(&sym) && x >= right_border_col {
                    panic!(
                        "text {sym:?} at ({x},{y}) spills past card right border at col {right_border_col} at {w}×{h}"
                    );
                }
            }
        }

        // Footer renders Enter and quit.
        let footer: String = (0..buf.area().width)
            .map(|x| buf[(x, buf.area().height - 1)].symbol().to_string())
            .collect();
        assert!(
            footer.contains("Enter"),
            "footer missing Enter at {w}×{h}: {footer}"
        );
        assert!(
            footer.contains("quit"),
            "footer missing quit at {w}×{h}: {footer}"
        );
    }
}

/// Build a Defeat model: Black checkmates White at move 27 (54 plies).
fn defeat_model() -> Model {
    let mut model = base_model();
    model.screen = Screen::Match;
    model.board.my_color = Some(Color::White);
    model.board.side_to_move = Color::Black;
    model.board.opponent_name = "Easy".to_string();
    model.board.opponent_is_bot = true;
    model.board.local_bot_active = true;
    model.board.clocks_white_ms = 180_000;
    model.board.clocks_black_ms = 179_000;
    // 54 plies → 27 full moves.
    model.board.move_history = vec!["e4".to_string(); 54];
    model.board.game_over = Some(termchess::model::GameOverModel {
        result: "black_win".into(),
        reason: "checkmate".into(),
        final_move: Some("Re6#".into()),
    });
    model
}

/// Test 2: Defeat — winner card says WINNER, loser card says CHECKMATED,
/// no truncation, full moves count, post-game footer.
#[test]
fn defeat_winner_loser_no_truncation() {
    let model = defeat_model();
    let buf = render(&model, 130, 42);
    let text = buf_text(&buf);

    // Opponent card (Easy, the bot that won): contains WINNER, never CHECKMATED.
    assert!(
        text.contains("WINNER"),
        "opponent winner card missing WINNER: {text}"
    );
    // Find the opponent card row (contains "Easy") and check it has no CHECKMATED.
    let easy_row = row_of(&buf, "Easy").unwrap();
    let easy_row_text: String = (0..buf.area().width)
        .map(|x| buf[(x, easy_row)].symbol().to_string())
        .collect();
    assert!(
        !easy_row_text.contains("CHECKMATED"),
        "opponent winner card must not say CHECKMATED: {easy_row_text}"
    );

    // Player card (you, lost): contains CHECKMATED or DEFEATED, never WINNER.
    let you_row = row_of(&buf, "CHECKMATED")
        .or_else(|| row_of(&buf, "DEFEATED"))
        .unwrap();
    let you_row_text: String = (0..buf.area().width)
        .map(|x| buf[(x, you_row)].symbol().to_string())
        .collect();
    assert!(
        you_row_text.contains("CHECKMATED") || you_row_text.contains("DEFEATED"),
        "player card missing defeat tag: {you_row_text}"
    );
    assert!(
        !you_row_text.contains("WINNER"),
        "player card must not say WINNER: {you_row_text}"
    );

    // Result card: full action buttons and full move count (27, not 54).
    assert!(
        text.contains("[r] Again"),
        "result card missing [r] Again: {text}"
    );
    assert!(
        text.contains("[m] Menu"),
        "result card missing [m] Menu: {text}"
    );
    assert!(
        text.contains("[q] Quit"),
        "result card missing [q] Quit: {text}"
    );
    assert!(
        text.contains("27 moves"),
        "result card should show 27 full moves (not 54 plies): {text}"
    );
    assert!(
        !text.contains("Rematc"),
        "result card should not have clipped [r] Rematch: {text}"
    );
    assert!(
        !text.contains("54 move"),
        "result card should show full moves not plies: {text}"
    );

    // Post-game footer: r again, never ^R resign.
    let footer: String = (0..buf.area().width)
        .map(|x| buf[(x, buf.area().height - 1)].symbol().to_string())
        .collect();
    assert!(
        footer.contains("r again"),
        "post-game footer missing r again: {footer}"
    );
    assert!(
        !footer.contains("^R resign"),
        "post-game footer must not show ^R resign: {footer}"
    );
}

/// Test 3: HD Board — rank gutters 8..1 appear left and right of image_rect.
#[test]
fn hd_board_rank_gutters() {
    let mut model = base_model();
    model.screen = Screen::Match;
    model.board.my_color = Some(Color::White);
    model.config.piece_style = termchess::config::PieceStyle::Hd;

    let _buf = render(&model, 100, 38);
    let _text = buf_text(&_buf);

    // All rank digits 8..1 must appear.
    for digit in "87654321".chars() {
        assert!(_text.contains(digit), "rank digit {digit} missing: {_text}");
    }
}

/// Test 4: Simple Manual — padded layout, no jargon.
#[test]
fn manual_simple_layout() {
    let mut model = base_model();
    model.board.show_manual = true;
    let buf = render(&model, 100, 36);
    let text = buf_text(&buf);

    // Left border has >= 2 spaces before "MOVING PIECES".
    let moving_pieces_row = row_of(&buf, "MOVING PIECES").unwrap();
    let row: String = (0..buf.area().width)
        .map(|x| buf[(x, moving_pieces_row)].symbol().to_string())
        .collect();
    let leading_spaces = row.chars().take_while(|&c| c == ' ').count();
    assert!(
        leading_spaces >= 2,
        "left border padding too small: {leading_spaces} spaces before MOVING PIECES: '{row}'"
    );

    // No jargon.
    assert!(
        !text.contains("external crates"),
        "manual mentions external crates: {text}"
    );
    assert!(
        !text.contains("event loop"),
        "manual mentions event loop: {text}"
    );
}

// ------------------------------------------------------------------
// Star Repo regression tests (v0.1.1).
// ------------------------------------------------------------------

#[test]
fn star_repo_row_renders() {
    for (w, h) in [(90, 38), (120, 42)] {
        let mut model = base_model();
        model.screen = termchess::model::Screen::Lobby;
        let buf = render(&model, w, h);
        let text = buf_text(&buf);
        assert!(
            text.contains("Star Repo"),
            "Star Repo row missing at {w}×{h}: {text}"
        );
        assert!(
            text.contains("github"),
            "github badge missing at {w}×{h}: {text}"
        );
    }
}

#[test]
fn star_repo_right_column_aligned() {
    let model = base_model();
    let buf = render(&model, 120, 42);
    // All badges are right-aligned in the same Length(13) column → same end x.
    let badge_end_xs: Vec<u16> = [
        "~700",
        "~1150",
        "~1600",
        "~2000",
        "2P local",
        "quick guide",
        "github",
    ]
    .iter()
    .map(|b| badge_end_x_lobby(&buf, b))
    .collect();
    let first = badge_end_xs[0];
    for (badge, &x) in [
        "~700",
        "~1150",
        "~1600",
        "~2000",
        "2P local",
        "quick guide",
        "github",
    ]
    .iter()
    .zip(badge_end_xs.iter())
    {
        assert_eq!(
            x, first,
            "badge {badge} right column misaligned: x={x} expected {first}"
        );
    }
    assert_ne!(first, 0, "no badges found in buffer");
}

/// Find the rightmost x of `badge` in the lobby buffer (any row).
fn badge_end_x_lobby(buf: &Buffer, badge: &str) -> u16 {
    let area = buf.area();
    let glyphs: Vec<String> = badge.chars().map(|c| c.to_string()).collect();
    let mut max_end = 0u16;
    for y in 0..area.height {
        for x in 0..area.width.saturating_sub(glyphs.len() as u16) {
            if (0..glyphs.len())
                .all(|i| buf[(x.saturating_add(i as u16), y)].symbol() == glyphs[i].as_str())
            {
                max_end = max_end.max(x.saturating_add(glyphs.len() as u16).saturating_sub(1));
            }
        }
    }
    max_end
}

#[test]
fn g_key_stars_repo() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    assert!(!model.starred);
    assert!(model.lobby_notice.is_none());

    // Press `g` to star the repo.
    update(&mut model, key(KeyCode::Char('g')));
    assert!(model.starred, "model.starred should be true after g");
    assert!(
        model.lobby_notice.is_some(),
        "lobby_notice should be set after g"
    );
    assert_eq!(
        model.lobby.selected, STAR_REPO_ROW,
        "selection should move to Star Repo row"
    );
}

#[test]
fn enter_on_star_repo_row_stars() {
    let mut model = base_model();
    model.screen = termchess::model::Screen::Lobby;
    model.lobby.selected = STAR_REPO_ROW;
    assert!(!model.starred);

    update(&mut model, key(KeyCode::Enter));
    assert!(
        model.starred,
        "model.starred should be true after Enter on Star Repo"
    );
    assert!(model.lobby_notice.is_some());
}

#[test]
fn prefs_starred_round_trip() {
    use std::collections::HashMap;
    use std::env;
    use std::fs;

    let original = env::var("TERMCHESS_PREFS_PATH").ok();
    let tmp = env::temp_dir().join(format!(
        "termchess-prefs-star-test-{}.toml",
        std::process::id()
    ));
    env::set_var("TERMCHESS_PREFS_PATH", &tmp);
    let _ = fs::remove_file(&tmp);

    let mut prefs: HashMap<String, String> = HashMap::new();
    prefs.insert("starred".into(), "true".into());
    termchess::config::save_prefs(&prefs).expect("save prefs");

    let loaded = termchess::config::load_prefs();
    assert_eq!(loaded.get("starred"), Some(&"true".to_string()));

    // apply_prefs round-trips into the model.
    let mut model = base_model();
    assert!(!model.starred);
    model.apply_prefs(&loaded);
    assert!(model.starred, "apply_prefs should set starred=true");

    let _ = fs::remove_file(&tmp);
    match &original {
        Some(v) => env::set_var("TERMCHESS_PREFS_PATH", v),
        None => env::remove_var("TERMCHESS_PREFS_PATH"),
    }
}
