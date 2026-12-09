//! Snapshot tests: render every screen to a `ratatui::Buffer` at 100×30 and
//! 60×20 and assert key content is present. No terminal is touched.

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::Terminal;
use std::collections::BTreeMap;
use termchess::config::{ColorChoice, Config, PieceStyle, UrlSource};
use termchess::message::{BoardMsg, LobbyMsg, Msg};
use termchess::model::Model;
use termchess::protocol::{ChatBroadcast, GameOver, MatchFound, ServerEvent, User};
use termchess::update::update;
use termchess::view;

fn base_config() -> Config {
    Config {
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
    }
}

fn render_at(model: &Model, width: u16, height: u16, tick: u64) -> Buffer {
    let rect = Rect {
        x: 0,
        y: 0,
        width,
        height,
    };
    let mut buf = Buffer::empty(rect);
    view::render(&mut buf, rect, model, tick);
    buf
}

fn buf_text(buf: &Buffer) -> String {
    let mut out = String::new();
    let area = buf.area();
    for y in 0..area.height {
        for x in 0..area.width {
            let cell = &buf[(x, y)];
            out.push_str(cell.symbol());
        }
        out.push('\n');
    }
    out
}

fn connect_model() -> Model {
    Model::new(base_config())
}

fn lobby_model() -> Model {
    let mut m = Model::new(base_config());
    update(&mut m, Msg::Connect);
    m
}

fn queued_model() -> Model {
    let mut m = lobby_model();
    update(&mut m, Msg::Lobby(LobbyMsg::QueueJoin));
    m
}

fn error_model() -> Model {
    let mut m = lobby_model();
    update(&mut m, Msg::Error("server error".into()));
    m
}

#[test]
fn snapshot_connect_100x30() {
    let m = connect_model();
    let buf = render_at(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("connect"), "connect title missing");
    assert!(text.contains("127.0.0.1"), "url missing");
}

#[test]
fn snapshot_connect_60x20() {
    let m = connect_model();
    let buf = render_at(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("connect"));
    assert!(text.contains("127.0.0.1"));
}

#[test]
fn snapshot_lobby_idle_100x30() {
    let m = lobby_model();
    let buf = render_at(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("TERMCHESS"), "lobby title missing");
    assert!(text.contains("guest"), "guest user missing");
}

#[test]
fn snapshot_lobby_idle_60x20() {
    let m = lobby_model();
    let buf = render_at(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("TERMCHESS"));
    assert!(text.contains("guest"));
}

#[test]
fn snapshot_lobby_queued_100x30() {
    let m = queued_model();
    let buf = render_at(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("Searching"), "queueing missing: {text}");
}

#[test]
fn snapshot_lobby_queued_60x20() {
    let m = queued_model();
    let buf = render_at(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("Searching"), "queue missing: {text}");
}

#[test]
fn snapshot_lobby_error_100x30() {
    let m = error_model();
    let buf = render_at(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("error"));
}

#[test]
fn snapshot_lobby_error_60x20() {
    let m = error_model();
    let buf = render_at(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("error"));
}

fn render_with_backend(model: &Model, width: u16, height: u16, tick: u64) -> Buffer {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let size = frame.area();
            let buf = frame.buffer_mut();
            view::render(buf, size, model, tick);
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

fn match_model() -> Model {
    let mut m = Model::new(base_config());
    update(&mut m, Msg::Connect);
    update(
        &mut m,
        Msg::ServerEvent(ServerEvent::MatchFound(MatchFound {
            match_id: "m1".into(),
            rated: true,
            color: "white".into(),
            you: User {
                user_id: "u1".into(),
                username: "sachin".into(),
                rating: 1420,
                games_played: 10,
                wins: 5,
                losses: 3,
                draws: 2,
                is_bot: false,
                legend_id: String::new(),
                style_tag: String::new(),
            },
            opponent: User {
                user_id: "u2".into(),
                username: "magnus".into(),
                rating: 1495,
                games_played: 12,
                wins: 6,
                losses: 4,
                draws: 2,
                is_bot: false,
                legend_id: String::new(),
                style_tag: String::new(),
            },
            time_control: termchess::protocol::TimeControl {
                initial_ms: 600_000,
                increment_ms: 0,
            },
            started_at: "t".into(),
        })),
    );
    m
}

fn offline_match_model() -> Model {
    let mut config = base_config();
    config.offline = true;
    let mut m = Model::new(config);
    // Start an offline bot match vs Carlsen (White plays first).
    m.lobby.mode = termchess::model::LobbyMode::LegendSelect {
        selected_idx: 0,
        play_as: termchess::model::PlayColor::White,
    };
    update(&mut m, Msg::Lobby(LobbyMsg::StartBotMatch));
    m
}

#[test]
fn snapshot_offline_match_board_labels_100x30() {
    let m = offline_match_model();
    let buf = render_with_backend(&m, 100, 30, 0);
    let text = buf_text(&buf);
    // All 8 file labels must appear (a through h).
    for c in "abcdefgh".chars() {
        assert!(
            text.contains(c),
            "file label '{c}' missing from board: {text}"
        );
    }
    // No hardcoded Ruy Lopez history.
    assert!(
        !text.contains("Bb5"),
        "hardcoded Bb5 should not appear: {text}"
    );
    assert!(
        !text.contains("Nbd7"),
        "hardcoded Nbd7 should not appear: {text}"
    );
    // History should be empty at start.
    assert!(
        text.contains("no moves yet"),
        "empty history hint missing: {text}"
    );
}

#[test]
fn snapshot_offline_match_board_labels_60x20() {
    let m = offline_match_model();
    let buf = render_with_backend(&m, 60, 20, 0);
    let text = buf_text(&buf);
    for c in "abcdefgh".chars() {
        assert!(
            text.contains(c),
            "file label '{c}' missing from board: {text}"
        );
    }
}

fn chat_focused_model() -> Model {
    let mut m = match_model();
    update(
        &mut m,
        Msg::ServerEvent(ServerEvent::ChatBroadcast(ChatBroadcast {
            match_id: "m1".into(),
            from: "u2".into(),
            from_username: "magnus".into(),
            text: "gl hf".into(),
            seq: 1,
            at: "t".into(),
            system: false,
        })),
    );
    update(&mut m, Msg::Board(BoardMsg::ToggleFocus));
    m
}

#[test]
fn snapshot_chat_focused_100x30() {
    let m = chat_focused_model();
    let buf = render_with_backend(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("gl hf"), "chat message missing: {text}");
    assert!(text.contains("magnus"), "username missing: {text}");
}

#[test]
fn snapshot_chat_focused_60x20() {
    let m = chat_focused_model();
    let buf = render_with_backend(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("gl hf"));
}

#[test]
fn snapshot_command_palette_100x30() {
    let mut m = match_model();
    update(&mut m, Msg::Board(BoardMsg::CommandOpen));
    update(&mut m, Msg::Board(BoardMsg::CommandInput('r')));
    let buf = render_with_backend(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains(":r"), "command input missing: {text}");
    assert!(text.contains("resign"), "resign missing: {text}");
    assert!(text.contains("reconnect"), "reconnect missing: {text}");
}

#[test]
fn snapshot_command_palette_unknown_60x20() {
    let mut m = match_model();
    update(&mut m, Msg::Board(BoardMsg::CommandOpen));
    for c in "frobnicate".chars() {
        update(&mut m, Msg::Board(BoardMsg::CommandInput(c)));
    }
    let buf = render_with_backend(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(
        text.contains("unknown command"),
        "inline error missing: {text}"
    );
}

#[test]
fn snapshot_resign_confirm_100x30() {
    let mut m = match_model();
    update(&mut m, Msg::Board(BoardMsg::Resign));
    let buf = render_with_backend(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(
        text.contains("resign the game"),
        "resign confirm missing: {text}"
    );
    assert!(text.contains("y = resign"), "hint missing: {text}");
}

#[test]
fn snapshot_game_over_100x30() {
    let mut m = match_model();
    let mut delta = BTreeMap::new();
    delta.insert("white".into(), 12);
    update(
        &mut m,
        Msg::ServerEvent(ServerEvent::GameOver(GameOver {
            match_id: "m1".into(),
            result: "white_win".into(),
            reason: "checkmate".into(),
            winner: "u1".into(),
            rating_delta: delta,
            new_ratings: BTreeMap::new(),
            final_fen: "fen".into(),
            pgn: "1. e4 e5 2. Qxf7#".into(),
            ended_at: "t".into(),
        })),
    );
    let buf = render_with_backend(&m, 100, 30, 0);
    let text = buf_text(&buf);
    // Human-readable title, never a raw enum string.
    assert!(text.contains("CHECKMATE"), "human title missing: {text}");
    assert!(
        !text.contains("white_win") && !text.contains("black_win"),
        "raw result enum must not leak: {text}"
    );
    assert!(text.contains("Qxf7#"), "final move missing: {text}");
    assert!(text.contains("+12"), "rating delta missing: {text}");
    // No stale CHECK! banner under the game-over modal.
    assert!(!text.contains("CHECK!"), "stale check banner: {text}");
    assert!(text.contains("[r] Rematch"), "rematch hint missing: {text}");
    assert!(text.contains("[l] Lobby"), "lobby hint missing: {text}");
    assert!(text.contains("[q] Quit"), "quit hint missing: {text}");
}

#[test]
fn snapshot_reconnect_banner_100x30() {
    let mut m = match_model();
    update(
        &mut m,
        Msg::Reconnecting {
            attempt: 2,
            retry_in_ms: 8_000,
        },
    );
    let buf = render_with_backend(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("reconnecting"), "banner missing: {text}");
    assert!(text.contains("#2"), "attempt missing: {text}");
    assert!(text.contains("8s"), "countdown missing: {text}");
}

#[test]
fn snapshot_reconnect_banner_60x20() {
    let mut m = match_model();
    update(
        &mut m,
        Msg::Reconnecting {
            attempt: 2,
            retry_in_ms: 8_000,
        },
    );
    let buf = render_with_backend(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("reconnecting"));
}
