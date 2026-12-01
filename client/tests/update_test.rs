//! Integration tests for the pure TEA update function.

use std::time::Duration;
use termchess::config::{ColorChoice, Config, UrlSource};
use termchess::message::{LobbyMsg, Msg};
use termchess::model::Model;
use termchess::protocol::User;
use termchess::update::update;

fn base_model() -> Model {
    Model::new(Config {
        server_url: "ws://127.0.0.1:8080/ws".into(),
        url_source: UrlSource::Default,
        ascii: false,
        color: ColorChoice::Auto,
        version: "0.1.0".into(),
    })
}

#[test]
fn connect_transitions_to_lobby() {
    let mut model = base_model();
    assert!(!model.connected());
    update(&mut model, Msg::Connect);
    assert_eq!(model.screen, termchess::model::Screen::Lobby);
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
            }),
        },
    );
    assert!(model.connected());
    assert_eq!(model.lobby.rating, 1500);
    assert_eq!(model.lobby.wld(), "5W 3L 2D");
}

#[test]
fn disconnected_banner() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(&mut model, Msg::Disconnected);
    assert!(model.lobby.disconnected);
    assert!(!model.connected());
}

#[test]
fn queue_join_leave() {
    let mut model = base_model();
    update(&mut model, Msg::Connect);
    update(&mut model, Msg::Lobby(LobbyMsg::QueueJoin));
    assert!(model.lobby.queued);
    update(&mut model, Msg::Lobby(LobbyMsg::QueueLeave));
    assert!(!model.lobby.queued);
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
