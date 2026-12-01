//! Pure Elm-style update: `update(model, msg) -> (Model, Option<Cmd>)`.
//! Zero IO, no tokio, no std::net, no std::fs.

use crate::command::Cmd;
use crate::message::{LobbyMsg, Msg};
use crate::model::{ConnState, FriendRoom, Model, Screen};
use crate::protocol::{ClientMsg, QueueLeave};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TICK_MS: u64 = 250;
const ERROR_FLASH_MS: u64 = 600;
const MAX_INBOUND_PER_FRAME: usize = 256;

/// Apply a message to the model, returning the next model and an optional
/// command for the runtime to execute.
pub fn update(model: &mut Model, msg: Msg) -> Option<Cmd> {
    match msg {
        Msg::Tick => {
            model.last_tick = Instant::now();
            if model.lobby.queued {
                if let Some(start) = model.lobby.queue_start {
                    model.lobby.queue_elapsed_ms = start.elapsed().as_millis() as u64;
                }
            }
            if let Some(remaining) = model.lobby.retry_countdown_ms {
                model.lobby.retry_countdown_ms = Some(remaining.saturating_sub(TICK_MS));
            }
            // Error flash expiry.
            if let Some(at) = model.error_at {
                if at.elapsed() > Duration::from_millis(ERROR_FLASH_MS) {
                    model.error = None;
                    model.error_at = None;
                }
            }
            None
        }
        Msg::Render => None,
        Msg::Input(event) => {
            // Input is interpreted by the active screen. Key-to-action
            // mapping is filled in by TICKET-13/TICKET-14; here we route to
            // screen handlers that translate terminal events into lobby msgs.
            match model.screen {
                Screen::Connect => handle_connect_input(model, event),
                Screen::Lobby => {
                    // Key-to-lobby-msg mapping is implemented in TICKET-13.
                    let _ = event;
                }
            }
            None
        }
        Msg::Connect => {
            model.conn = ConnState::Connecting;
            model.screen = Screen::Lobby;
            Some(Cmd::Connect {
                url: model.config.server_url.clone(),
                config: model.config.clone(),
            })
        }
        Msg::Connected { user } => {
            model.conn = ConnState::Connected;
            model.user = user.clone();
            if let Some(u) = user {
                model.lobby.rating = u.rating;
                model.lobby.wins = u.wins;
                model.lobby.losses = u.losses;
                model.lobby.draws = u.draws;
            }
            model.lobby.disconnected = false;
            model.lobby.retry_countdown_ms = None;
            None
        }
        Msg::Disconnected => {
            model.conn = ConnState::Disconnected;
            model.lobby.disconnected = true;
            None
        }
        Msg::Reconnecting { attempt } => {
            model.conn = ConnState::Reconnecting { attempt };
            None
        }
        Msg::ServerEvent(event) => handle_server_event(model, event),
        Msg::Error(msg) => {
            model.error = Some(msg);
            model.error_at = Some(Instant::now());
            None
        }
        Msg::Lobby(msg) => update_lobby(model, msg),
        Msg::ClearError => {
            model.error = None;
            model.error_at = None;
            None
        }
        Msg::HelpToggle => {
            model.show_help = !model.show_help;
            None
        }
        Msg::QuitConfirm { confirmed } => {
            if confirmed {
                model.screen = Screen::Connect;
            }
            model.lobby.show_quit_confirm = false;
            None
        }
        Msg::Quit => None,
    }
}

/// Max number of inbound messages processed per frame.
pub fn max_inbound_per_frame() -> usize {
    MAX_INBOUND_PER_FRAME
}

fn handle_connect_input(_model: &mut Model, _event: crossterm::event::Event) {
    // Connect screen: Enter triggers Msg::Connect (handled by the runtime
    // input layer). Nothing to do here yet.
}

fn update_lobby(model: &mut Model, msg: LobbyMsg) -> Option<Cmd> {
    match msg {
        LobbyMsg::ToggleRated => {
            model.lobby.rated = !model.lobby.rated;
            None
        }
        LobbyMsg::SelectTimeControl(idx) => {
            if idx < model.lobby.time_controls.len() {
                model.lobby.time_control_idx = idx;
            }
            None
        }
        LobbyMsg::QueueJoin => {
            model.lobby.queued = true;
            model.lobby.queue_start = Some(Instant::now());
            model.lobby.queue_elapsed_ms = 0;
            Some(Cmd::Send(ClientMsg::QueueJoin(
                crate::protocol::QueueJoin {
                    time_control: model.lobby.time_control().clone(),
                    rated: Some(model.lobby.rated),
                },
            )))
        }
        LobbyMsg::QueueLeave => {
            model.lobby.queued = false;
            model.lobby.queue_start = None;
            model.lobby.queue_elapsed_ms = 0;
            Some(Cmd::Send(ClientMsg::QueueLeave(QueueLeave)))
        }
        LobbyMsg::CreateFriendRoom => {
            let tc = model.lobby.time_control().clone();
            let code = util::friend_code();
            let share = format!(
                "Join my termchess friend room: {} ({})",
                code,
                tc.initial_ms / 60_000
            );
            model.lobby.friend_room = Some(FriendRoom {
                code: code.clone(),
                share_text: share,
                expires_at: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
                    .saturating_add(900)
                    .to_string(),
            });
            Some(Cmd::Send(ClientMsg::CreateFriendRoom(
                crate::protocol::CreateFriendRoom {
                    time_control: tc,
                    color_pref: "random".into(),
                    rated: Some(model.lobby.rated),
                },
            )))
        }
        LobbyMsg::JoinFriendRoom => {
            let code = model.lobby.join_code.trim().to_string();
            if code.is_empty() {
                model.error = Some("enter a friend-room code".into());
                model.error_at = Some(Instant::now());
                return None;
            }
            Some(Cmd::Send(ClientMsg::JoinFriendRoom(
                crate::protocol::JoinFriendRoom { code },
            )))
        }
        LobbyMsg::EditJoinCode(text) => {
            model.lobby.join_code = text;
            None
        }
        LobbyMsg::SetLiveMatches(n) => {
            model.lobby.live_matches = n;
            None
        }
        LobbyMsg::SetUser(user) => {
            model.user = Some(user.clone());
            model.lobby.rating = user.rating;
            model.lobby.wins = user.wins;
            model.lobby.losses = user.losses;
            model.lobby.draws = user.draws;
            None
        }
    }
}

fn handle_server_event(model: &mut Model, event: crate::protocol::ServerEvent) -> Option<Cmd> {
    use crate::protocol::ServerEvent::*;
    match event {
        MatchFound(mf) => {
            model.lobby.queued = false;
            model.lobby.queue_start = None;
            model.user = Some(mf.you.clone());
            model.lobby.rating = mf.you.rating;
            // Transition to match screen is handled by TICKET-13; here we
            // record the match and stay in lobby.
            None
        }
        BoardStateSync(_sync) => {
            // Match sync handled in TICKET-13.
            None
        }
        ChatBroadcast(_) => None,
        GameOver(_) => None,
        Error(err) => {
            model.error = Some(err.message);
            model.error_at = Some(Instant::now());
            None
        }
        FriendRoomCreated(frc) => {
            model.lobby.friend_room = Some(FriendRoom {
                code: frc.code,
                share_text: frc.share_text,
                expires_at: frc.expires_at,
            });
            None
        }
        FriendRoomJoined(_) => None,
        MoveApplied(_) => None,
        OpponentDisconnected(_) => {
            model.lobby.disconnected = true;
            model.lobby.retry_countdown_ms = Some(30_000);
            None
        }
        OpponentReconnected(_) => {
            model.lobby.disconnected = false;
            model.lobby.retry_countdown_ms = None;
            None
        }
        DrawOffer(_) => None,
        ServerNotice(notice) => {
            model.error = Some(notice.text);
            model.error_at = Some(Instant::now());
            None
        }
        Pong(_) => None,
        Unknown { kind, .. } => {
            model.error = Some(format!("unknown server event: {kind}"));
            model.error_at = Some(Instant::now());
            None
        }
    }
}

pub mod util {
    /// Generate a 6-char Crockford base32 friend-room code.
    pub fn friend_code() -> String {
        const CHARS: &[u8] = b"23456789CFGHJMPQRVWX";
        let mut state = std::time::SystemTime::now()
            .elapsed()
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            .wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut code = String::with_capacity(6);
        for _ in 0..6 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((state >> 33) % CHARS.len() as u64) as usize;
            code.push(CHARS[idx] as char);
        }
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColorChoice, Config, UrlSource};
    use crate::protocol::User;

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
        let _cmd = update(&mut model, Msg::Connect);
        assert_eq!(model.screen, Screen::Lobby);
        matches!(model.conn, ConnState::Connecting);
    }

    #[test]
    fn connected_updates_user_stats() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let _ = update(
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
    fn disconnected_sets_banner() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let _ = update(&mut model, Msg::Disconnected);
        assert!(model.lobby.disconnected);
        assert!(!model.connected());
    }

    #[test]
    fn queue_toggle_and_elapsed() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let cmd = update(&mut model, Msg::Lobby(LobbyMsg::QueueJoin));
        assert!(model.lobby.queued);
        assert!(cmd.is_some());
        let cmd = update(&mut model, Msg::Lobby(LobbyMsg::QueueLeave));
        assert!(!model.lobby.queued);
        assert!(cmd.is_some());
    }

    #[test]
    fn toggle_rated() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        assert!(model.lobby.rated);
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::ToggleRated));
        assert!(!model.lobby.rated);
    }

    #[test]
    fn error_flash_expires() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Error("boom".into()));
        assert!(model.error.is_some());
        // Advance time beyond the flash window by manipulating last_tick is
        // not enough; error_at is the source. Simulate by setting error_at in
        // the past.
        model.error_at = Some(Instant::now() - Duration::from_secs(10));
        let _ = update(&mut model, Msg::Tick);
        assert!(model.error.is_none());
    }

    #[test]
    fn max_inbound_limit_is_256() {
        assert_eq!(max_inbound_per_frame(), 256);
    }
}
