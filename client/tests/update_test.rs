//! Integration tests for the pure TEA update function.

use std::collections::BTreeMap;
use std::time::Duration;
use termchess::chess::board::Color;
use termchess::config::{ColorChoice, Config, PieceStyle, UrlSource};
use termchess::message::{BoardMsg, LobbyMsg, Msg};
use termchess::model::{FocusMode, Model, Screen};
use termchess::protocol::{ChatBroadcast, GameOver, ServerEvent, User};
use termchess::update::update;

fn base_model() -> Model {
    Model::new(Config {
        server_url: "ws://127.0.0.1:8080/ws".into(),
        username: String::new(),
        url_source: UrlSource::Default,
        ascii: false,
        color: ColorChoice::Auto,
        piece_style: PieceStyle::Unicode,
        version: "0.1.0".into(),
        manual_connect: false,
        offline: false,
        reduced_motion: false,
        no_splash: false,
        engine: None,
    })
}

#[test]
fn connect_transitions_to_lobby() {
    let mut model = base_model();
    assert!(!model.connected());
    update(&mut model, Msg::Connect);
    assert_eq!(model.screen, Screen::Lobby);
}

#[test]
fn connected_updates_stats() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(
        &mut model,
        Msg::Connected {
            user: Some(User {
                user_id: "u1".into(),
                username: "alice".into(),
                rating: 1500,
                games_played: 10,
                wins: 5,
                losses: 3,
                draws: 2,
                is_bot: false,
                legend_id: String::new(),
                style_tag: String::new(),
            }),
        },
    );
    assert!(model.connected());
    assert_eq!(model.screen, Screen::Lobby);
    assert_eq!(model.lobby.rating, 1500);
    assert_eq!(model.lobby.wld(), "5W 3L 2D");
}
#[test]
fn disconnected_banner() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(&mut model, Msg::Disconnected);
    assert!(matches!(
        model.conn,
        termchess::model::ConnStatus::Disconnected
    ));
    assert!(!model.connected());
}

#[test]
fn queue_join_leave() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(&mut model, Msg::Lobby(LobbyMsg::QueueJoin));
    assert!(matches!(
        model.lobby.mode,
        termchess::model::LobbyMode::SearchingQuickMatch { .. }
    ));
    update(&mut model, Msg::Lobby(LobbyMsg::QueueLeave));
    assert!(matches!(
        model.lobby.mode,
        termchess::model::LobbyMode::Browse
    ));
}

#[test]
fn toggle_rated_and_time_control() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    assert!(model.lobby.rated);
    update(&mut model, Msg::Lobby(LobbyMsg::ToggleRated));
    assert!(!model.lobby.rated);
    update(&mut model, Msg::Lobby(LobbyMsg::SelectTimeControl(2)));
    assert_eq!(model.lobby.time_control_idx, 2);
}

#[test]
fn error_flash_expires_after_600ms() {
    let mut model = base_model();
    update(&mut model, Msg::Error("boom".into()));
    assert!(model.error.is_some());
    model.error_at = Some(std::time::Instant::now() - Duration::from_secs(10));
    update(&mut model, Msg::Tick);
    assert!(model.error.is_none());
}

#[test]
fn update_never_allocates_cmd_on_tick() {
    let mut model = base_model();
    assert!(update(&mut model, Msg::Tick).is_none());
    assert!(update(&mut model, Msg::Render).is_none());
}

#[test]
fn focus_toggles_board_chat_command() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(&mut model, Msg::Board(BoardMsg::ToggleFocus));
    assert_eq!(model.board.focus, FocusMode::Chat);
    update(&mut model, Msg::Board(BoardMsg::ToggleFocus));
    assert_eq!(model.board.focus, FocusMode::Board);
    update(&mut model, Msg::Board(BoardMsg::CommandOpen));
    assert_eq!(model.board.focus, FocusMode::Command);
    assert!(model.board.command.open);
    update(&mut model, Msg::Board(BoardMsg::CommandCancel));
    assert_eq!(model.board.focus, FocusMode::Board);
    assert!(!model.board.command.open);
}

#[test]
fn command_palette_filters_and_errors() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(&mut model, Msg::Board(BoardMsg::CommandOpen));
    // typing narrows the fuzzy palette
    update(&mut model, Msg::Board(BoardMsg::CommandInput('r')));
    assert!(model.board.command.input == "r");
    // unknown command produces an inline error
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('f')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('r')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('o')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('b')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('n')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('i')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('c')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('a')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandInput('t')));
    let _ = update(&mut model, Msg::Board(BoardMsg::CommandExecute));
    assert!(model.board.command.error.is_some());
    assert!(model
        .board
        .command
        .error
        .as_deref()
        .unwrap()
        .contains("unknown command"));
    update(&mut model, Msg::Board(BoardMsg::CommandCancel));
    assert_eq!(model.board.focus, FocusMode::Board);
}

#[test]
fn resign_confirm_y_sends_resign_n_cancels() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(&mut model, Msg::Board(BoardMsg::Resign));
    assert!(model.board.resign_confirm.shown);
    let cmd = update(
        &mut model,
        Msg::Board(BoardMsg::ResignConfirm { confirmed: true }),
    );
    assert!(!model.board.resign_confirm.shown);
    assert!(matches!(cmd, Some(termchess::command::Cmd::Send(_))));
    let mut model2 = base_model();
    update(&mut model2, Msg::Connect);
    update(&mut model2, Msg::Board(BoardMsg::Resign));
    let cmd = update(
        &mut model2,
        Msg::Board(BoardMsg::ResignConfirm { confirmed: false }),
    );
    assert!(!model2.board.resign_confirm.shown);
    assert!(cmd.is_none());
}

#[test]
fn game_over_overlay_shown() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(
        &mut model,
        Msg::Board(BoardMsg::GameOverShown {
            result: "white_win".into(),
            reason: "checkmate".into(),
            final_move: Some("Qxf7#".into()),
            rating_delta: 12,
        }),
    );
    assert!(model.board.game_over.shown);
    assert_eq!(model.board.game_over.reason, "checkmate");
    assert_eq!(model.board.game_over.rating_delta, 12);
    assert_eq!(model.board.game_over.final_move.as_deref(), Some("Qxf7#"));
    update(&mut model, Msg::Board(BoardMsg::Rematch));
    assert!(!model.board.game_over.shown);
}

#[test]
fn server_event_game_over_shows_overlay() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    model.board.my_color = Some(Color::White);
    let mut delta = BTreeMap::new();
    delta.insert("white".into(), 12);
    update(
        &mut model,
        Msg::ServerEvent(ServerEvent::GameOver(GameOver {
            match_id: "m1".into(),
            result: "white_win".into(),
            reason: "checkmate".into(),
            winner: "u1".into(),
            rating_delta: delta.clone(),
            new_ratings: BTreeMap::new(),
            final_fen: "fen".into(),
            pgn: "1. e4 e5 2. Qxf7#".into(),
            ended_at: "t".into(),
        })),
    );
    assert!(model.board.game_over.shown);
    assert_eq!(model.board.game_over.reason, "checkmate");
    assert_eq!(model.board.game_over.final_move.as_deref(), Some("Qxf7#"));
    assert_eq!(model.board.game_over.rating_delta, 12);
}

#[test]
fn server_event_chat_broadcast_appends_message() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(
        &mut model,
        Msg::ServerEvent(ServerEvent::ChatBroadcast(ChatBroadcast {
            match_id: "m1".into(),
            from: "u1".into(),
            from_username: "alice".into(),
            text: "gl hf".into(),
            seq: 1,
            at: "t".into(),
            system: false,
        })),
    );
    assert_eq!(model.board.chat.messages.len(), 1);
    assert_eq!(model.board.chat.messages[0].user.as_deref(), Some("alice"));
    assert_eq!(model.board.chat.messages[0].text, "gl hf");
    assert!(!model.board.chat.messages[0].system);
}

#[test]
fn reconnecting_sets_banner_and_countdown() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(
        &mut model,
        Msg::Reconnecting {
            attempt: 3,
            retry_in_ms: 12_000,
        },
    );
    match model.conn {
        termchess::model::ConnStatus::Reconnecting {
            attempt,
            retry_in_s,
        } => {
            assert_eq!(attempt, 3);
            assert_eq!(retry_in_s, 12);
        }
        other => panic!("expected reconnecting, got {other:?}"),
    }
}

#[test]
fn reconnecting_blocks_command_and_resign() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    let colon = Msg::Input(crossterm::event::Event::Key(KeyEvent {
        code: KeyCode::Char(':'),
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let q = Msg::Input(crossterm::event::Event::Key(KeyEvent {
        code: KeyCode::Char('q'),
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    model.screen = Screen::Match;
    update(
        &mut model,
        Msg::Reconnecting {
            attempt: 1,
            retry_in_ms: 5_000,
        },
    );
    // ':' and 'q' are blocked while reconnecting
    assert!(update(&mut model, colon).is_none());
    assert_eq!(model.board.focus, FocusMode::Board);
    assert!(update(&mut model, q).is_none());
    assert!(!model.board.resign_confirm.shown);
}

#[test]
fn game_over_blocks_resign_and_quit() {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    let q = Msg::Input(crossterm::event::Event::Key(KeyEvent {
        code: KeyCode::Char('q'),
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let colon = Msg::Input(crossterm::event::Event::Key(KeyEvent {
        code: KeyCode::Char(':'),
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    model.screen = Screen::Match;
    update(
        &mut model,
        Msg::Board(BoardMsg::GameOverShown {
            result: "draw".into(),
            reason: "stalemate".into(),
            final_move: None,
            rating_delta: 0,
        }),
    );
    // resign/quit are blocked while game over is shown
    assert!(update(&mut model, q).is_none());
    assert!(!model.board.resign_confirm.shown);
    assert!(update(&mut model, colon).is_none());
    // rematch / lobby still work
    update(&mut model, Msg::Board(BoardMsg::Rematch));
    assert!(!model.board.game_over.shown);
}

#[test]
fn ctrl_c_quits_from_connect() {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    let ctrl_c = Msg::Input(Event::Key(KeyEvent {
        code: KeyCode::Char('c'),
        modifiers: KeyModifiers::CONTROL,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let mut model = base_model();
    assert!(!model.should_quit);
    update(&mut model, ctrl_c);
    assert!(model.should_quit);
}

#[test]
fn ctrl_c_quits_from_lobby() {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    let ctrl_c = Msg::Input(Event::Key(KeyEvent {
        code: KeyCode::Char('c'),
        modifiers: KeyModifiers::CONTROL,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let mut model = base_model();
    model.screen = Screen::Lobby;
    update(&mut model, ctrl_c);
    assert!(model.should_quit);
}

#[test]
fn ctrl_c_quits_from_match() {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    let ctrl_c = Msg::Input(Event::Key(KeyEvent {
        code: KeyCode::Char('c'),
        modifiers: KeyModifiers::CONTROL,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let mut model = base_model();
    model.screen = Screen::Match;
    update(&mut model, ctrl_c);
    assert!(model.should_quit);
}

#[test]
fn q_quits_from_connect() {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    let q = Msg::Input(Event::Key(KeyEvent {
        code: KeyCode::Char('q'),
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let mut model = base_model();
    assert!(!model.should_quit);
    update(&mut model, q);
    assert!(model.should_quit);
}

#[test]
fn enter_on_connect_reaches_lobby() {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    let mut model = base_model();
    assert_eq!(model.screen, Screen::Connect);
    assert!(!model.connected());

    let enter = Msg::Input(Event::Key(KeyEvent {
        code: KeyCode::Enter,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }));
    let cmd = update(&mut model, enter);
    assert!(cmd.is_some());
    assert_eq!(model.screen, Screen::Lobby);
    assert_eq!(model.conn, termchess::model::ConnStatus::Connecting);
}

#[test]
fn auto_auth_when_username_configured() {
    let mut model = base_model();
    model.config.username = "bob".into();
    update(&mut model, Msg::Connect);
    assert_eq!(model.conn, termchess::model::ConnStatus::Connecting);
    let cmd = update(&mut model, Msg::Connected { user: None });
    assert!(cmd.is_some());
    assert!(model.connected());
    match cmd {
        Some(termchess::command::Cmd::Send(termchess::protocol::ClientMsg::Auth(a)))
            if a.username == "bob" => {}
        other => panic!("expected auto-auth with username bob, got {other:?}"),
    }
}
