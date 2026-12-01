//! The UI model. `update` transitions this; `view` renders it. ui modules
//! never mutate `Model` directly.

use crate::config::Config;
use crate::protocol::{TimeControl, User};
use std::time::Instant;

/// Top-level screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Lobby,
}

/// Connection lifecycle state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting { attempt: u32 },
}

/// A persisted friend room.
#[derive(Debug, Clone)]
pub struct FriendRoom {
    pub code: String,
    pub share_text: String,
    pub expires_at: String,
}

/// Lobby screen state.
#[derive(Debug, Clone)]
pub struct LobbyModel {
    pub rating: i32,
    pub wins: i32,
    pub losses: i32,
    pub draws: i32,
    pub time_controls: Vec<TimeControl>,
    pub time_control_idx: usize,
    pub rated: bool,
    pub queued: bool,
    pub queue_elapsed_ms: u64,
    pub queue_tolerance_ms: u64,
    pub queue_start: Option<Instant>,
    pub friend_room: Option<FriendRoom>,
    pub join_code: String,
    pub live_matches: u32,
    pub show_help: bool,
    pub show_quit_confirm: bool,
    pub disconnected: bool,
    pub retry_countdown_ms: Option<u64>,
    pub error: Option<String>,
    pub error_at: Option<Instant>,
}

impl Default for LobbyModel {
    fn default() -> Self {
        let time_controls = vec![
            TimeControl {
                initial_ms: 180_000,
                increment_ms: 0,
            },
            TimeControl {
                initial_ms: 600_000,
                increment_ms: 0,
            },
            TimeControl {
                initial_ms: 180_000,
                increment_ms: 5000,
            },
        ];
        Self {
            rating: 0,
            wins: 0,
            losses: 0,
            draws: 0,
            time_controls,
            time_control_idx: 0,
            rated: true,
            queued: false,
            queue_elapsed_ms: 0,
            queue_tolerance_ms: 200,
            queue_start: None,
            friend_room: None,
            join_code: String::new(),
            live_matches: 0,
            show_help: false,
            show_quit_confirm: false,
            disconnected: false,
            retry_countdown_ms: None,
            error: None,
            error_at: None,
        }
    }
}

impl LobbyModel {
    pub fn time_control(&self) -> &TimeControl {
        &self.time_controls[self.time_control_idx]
    }

    pub fn wld(&self) -> String {
        format!("{}W {}L {}D", self.wins, self.losses, self.draws)
    }
}

/// Top-level model.
#[derive(Debug, Clone)]
pub struct Model {
    pub screen: Screen,
    pub conn: ConnState,
    pub config: Config,
    pub user: Option<User>,
    pub lobby: LobbyModel,
    pub show_help: bool,
    pub error: Option<String>,
    pub error_at: Option<Instant>,
    pub last_tick: Instant,
}

impl Model {
    pub fn new(config: Config) -> Self {
        let now = Instant::now();
        Self {
            screen: Screen::Connect,
            conn: ConnState::Disconnected,
            config,
            user: None,
            lobby: LobbyModel::default(),
            show_help: false,
            error: None,
            error_at: None,
            last_tick: now,
        }
    }

    pub fn connected(&self) -> bool {
        matches!(self.conn, ConnState::Connected)
    }
}

impl Default for Model {
    fn default() -> Self {
        Self::new(Config {
            server_url: crate::config::FALLBACK_SERVER_URL.to_string(),
            url_source: crate::config::UrlSource::Default,
            ascii: false,
            color: crate::config::ColorChoice::Auto,
            version: env!("CARGO_PKG_VERSION").to_string(),
        })
    }
}
