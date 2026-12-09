//! End-to-end auth handshake test: real Rust client + real Go chessd.
//! Requires chessd running on ws://127.0.0.1:8080/ws (started manually).
//! Asserts that connecting to chessd immediately authenticates the session
//! and that AuthOk updates the model's username/rating (not "guest · 0").

use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::timeout;

use termchess::command::{Cmd, Inbound};
use termchess::config::{ColorChoice, Config, PieceStyle, UrlSource};
use termchess::message::Msg;
use termchess::model::{LobbyItem, Model, Screen};
use termchess::net::ws::WsClient;
use termchess::protocol::{Auth, ClientMsg, ServerEvent};
use termchess::update::update;

#[tokio::test]
#[ignore = "requires a manually started WebSocket server on ws://127.0.0.1:8080/ws"]
async fn e2e_auth_handshake() {
    let ws_url = "ws://127.0.0.1:8080/ws".to_string();

    let (inbound_tx, mut inbound_rx) = mpsc::unbounded_channel::<Inbound>();
    let (outbound_tx, outbound_rx) = mpsc::unbounded_channel::<Cmd>();

    let ws = WsClient::new(ws_url.clone(), inbound_tx, outbound_rx);
    let running = ws.running();
    ws.spawn();

    // Wait for Connected (skip Disconnected/Reconnecting while connecting).
    for _ in 0..150 {
        match timeout(Duration::from_secs(2), inbound_rx.recv()).await {
            Ok(Some(Inbound::Connected)) => break,
            Ok(Some(_)) => {}
            Ok(None) => panic!("inbound channel closed before Connected"),
            Err(_) => panic!("timed out waiting for Connected"),
        }
    }

    // Send Auth over the WS (this is what app.rs does on Msg::Connected).
    outbound_tx
        .send(Cmd::Send(ClientMsg::Auth(Auth {
            username: "alice".into(),
            password: None,
            token: None,
            client: "termchess-tui".into(),
        })))
        .unwrap();

    // Read AuthOk from inbound.
    let mut auth_ok = None;
    for _ in 0..150 {
        match timeout(Duration::from_secs(2), inbound_rx.recv()).await {
            Ok(Some(Inbound::Event(ServerEvent::AuthOk(a)))) => {
                auth_ok = Some(a);
                break;
            }
            Ok(Some(_)) => {}
            Ok(None) => panic!("inbound channel closed before AuthOk"),
            Err(_) => panic!("timed out waiting for AuthOk"),
        }
    }
    let auth_ok = auth_ok.expect("never received AuthOk");
    // Username must be populated from AuthOk (not "guest").
    assert_eq!(
        auth_ok.user.username, "alice",
        "AuthOk user.username must be 'alice'"
    );

    // Apply AuthOk to model — header should now show alice (not guest).
    let mut model = Model::new(Config {
        server_url: ws_url,
        username: "alice".into(),
        url_source: UrlSource::Default,
        ascii: false,
        color: ColorChoice::Never,
        piece_style: PieceStyle::Unicode,
        version: "test".into(),
        manual_connect: false,
        offline: false,
        reduced_motion: false,
        no_splash: false,
        engine: None,
    });
    model.screen = Screen::Lobby;

    update(
        &mut model,
        Msg::ServerEvent(ServerEvent::AuthOk(auth_ok.clone())),
    );
    assert!(
        model.user.is_some(),
        "model.user should be Some after AuthOk"
    );
    assert_eq!(
        model.user.as_ref().unwrap().username,
        "alice",
        "header should show 'alice' not 'guest'"
    );

    // Select Play vs Legend and start a bot match vs Tal.
    model.lobby.selected = LobbyItem::PlayVsLegend;

    outbound_tx
        .send(Cmd::Send(ClientMsg::CreateBotMatch(
            termchess::protocol::CreateBotMatch {
                legend_id: "tal".into(),
                time_control: termchess::protocol::TimeControl {
                    initial_ms: 60000,
                    increment_ms: 0,
                },
                color_pref: "white".into(),
                rated: None,
            },
        )))
        .unwrap();

    // Clean up WsClient task.
    running.store(false, Ordering::Relaxed);
    let _ = outbound_tx.send(Cmd::Close);
}
