//! The UI model. `update` transitions this; `view` renders it. ui modules
//! never mutate `Model` directly.

use crate::chess::board::{Color, PieceKind, Square};
use crate::chess::input::MoveCandidate;
use crate::config::Config;
use crate::protocol::{TimeControl, User};
use crate::ui::theme::BoardSkin;
use std::time::Instant;

/// Top-level screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Lobby,
    Match,
}

/// Input mode for the current screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Normal,
}

/// Connection lifecycle state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnStatus {
    Offline,
    Connecting,
    Online { username: String, rating: i32 },
    Disconnected,
}

/// Which side the local player takes vs the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayColor {
    #[default]
    White,
    Random,
    Black,
}

/// The six legend opponents offered from the lobby, plus Pass & Play.
pub const OPPONENTS: &[(&str, &str, i32)] = &[
    ("carlsen", "Magnus Carlsen", 2850),
    ("tal", "Mikhail Tal", 2790),
    ("karpov", "Anatoly Karpov", 2780),
    ("fischer", "Bobby Fischer", 2785),
    ("anand", "Viswanathan Anand", 2770),
    ("morphy", "Paul Morphy", 2690),
];

/// Pass & Play slot index into `OPPONENTS`.
pub const PASS_AND_PLAY: usize = 6;

/// Available clocks in the lobby menu.
pub const CLOCKS: &[TimeControl] = &[
    TimeControl {
        initial_ms: 180_000,
        increment_ms: 0,
    }, // 3+0
    TimeControl {
        initial_ms: 300_000,
        increment_ms: 0,
    }, // 5+0
    TimeControl {
        initial_ms: 600_000,
        increment_ms: 0,
    }, // 10+0
];

/// No-clock slot index into `CLOCKS`.
pub const NO_CLOCK: usize = 3;

/// Lobby screen state.
#[derive(Debug, Clone, Default)]
pub struct LobbyModel {
    /// Index into `OPPONENTS` (`PASS_AND_PLAY` = Pass & Play).
    pub selected: usize,
    /// Side the local player takes (White / Random / Black).
    pub side: PlayColor,
    /// Index into `CLOCKS` (`NO_CLOCK` = none).
    pub clock_idx: usize,
}

/// Terminal game state. `None` while the game is live.
#[derive(Debug, Clone, Default)]
pub struct GameOverModel {
    pub result: String,    // "white_win" | "black_win" | "draw" | "timeout"
    pub reason: String,    // "checkmate" | "stalemate" | "insufficient material" | "timed out"
    pub final_move: Option<String>,
}

/// Board screen state.
#[derive(Debug, Default)]
pub struct BoardModel {
    pub fen: String,
    pub orientation_white_bottom: bool,
    pub cursor_square: Square,
    pub selected_square: Option<Square>,
    pub legal_targets: Vec<Square>,
    pub last_move_from: Option<Square>,
    pub last_move_to: Option<Square>,
    pub in_check: bool,
    /// Transient illegal-move flash message.
    pub error_flash: Option<String>,
    pub error_flash_at: Option<Instant>,
    /// Awaiting the player's promotion choice (Q/R/B/N).
    pub pending_promotion: Option<(Square, Square)>,
    pub clocks_white_ms: i32,
    pub clocks_black_ms: i32,
    pub clocks_active: Color,
    pub captured_white: Vec<PieceKind>,
    pub captured_black: Vec<PieceKind>,
    pub my_color: Option<Color>,
    pub side_to_move: Color,
    pub opponent_is_bot: bool,
    pub opponent_name: String,
    /// True while the bot thread is actively searching.
    pub bot_thinking: bool,
    /// Set when playing a local offline bot match.
    pub local_bot_active: bool,
    /// The legend the local bot is playing as.
    pub local_bot_legend: String,
    /// Receiver for the non-blocking offline bot's chosen move (None when not searching).
    pub bot_move_rx: Option<std::sync::mpsc::Receiver<MoveCandidate>>,
    /// Move history in SAN.
    pub move_history: Vec<String>,
    /// Active board skin (cycled with `s`).
    pub board_skin: BoardSkin,
    /// Square-typing state: first char (file) typed while waiting for rank.
    pub square_typing_file: Option<char>,
    /// Move input buffer for two-char square entry (file + rank).
    pub move_input: String,
    /// Set the instant the game ended; None while playing.
    pub game_over: Option<GameOverModel>,
}

impl BoardModel {
    pub fn new() -> Self {
        Self {
            fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string(),
            orientation_white_bottom: true,
            cursor_square: Square::from_alg("e1").unwrap(),
            selected_square: None,
            legal_targets: Vec::new(),
            last_move_from: None,
            last_move_to: None,
            in_check: false,
            error_flash: None,
            error_flash_at: None,
            pending_promotion: None,
            clocks_white_ms: 180_000,
            clocks_black_ms: 180_000,
            clocks_active: Color::White,
            captured_white: Vec::new(),
            captured_black: Vec::new(),
            my_color: None,
            side_to_move: Color::White,
            opponent_is_bot: false,
            opponent_name: String::new(),
            bot_thinking: false,
            local_bot_active: false,
            local_bot_legend: String::new(),
            bot_move_rx: None,
            move_history: Vec::new(),
            board_skin: BoardSkin::default(),
            square_typing_file: None,
            move_input: String::new(),
            game_over: None,
        }
    }

    pub fn board(&self) -> crate::chess::board::Board {
        crate::chess::board::parse_fen(&self.fen).unwrap_or_default()
    }

    /// Is the local player to move and the game not over?
    pub fn my_turn(&self) -> bool {
        self.game_over.is_none()
            && self.my_color.is_some()
            && self.side_to_move == self.my_color.unwrap()
    }

    /// Material lead for `color` (positive = ahead), in centipawns.
    pub fn material_lead(&self, color: Color) -> i32 {
        let engine = crate::chess::engine::Engine::from_fen_or_start(&self.fen);
        let bal = engine.material_balance();
        match color {
            Color::White => bal,
            Color::Black => -bal,
        }
    }
}

// Clone manually: `bot_move_rx` (an mpsc::Receiver) is not Clone, so it is
// reset to None on copy.
impl Clone for BoardModel {
    fn clone(&self) -> Self {
        Self {
            fen: self.fen.clone(),
            orientation_white_bottom: self.orientation_white_bottom,
            cursor_square: self.cursor_square,
            selected_square: self.selected_square,
            legal_targets: self.legal_targets.clone(),
            last_move_from: self.last_move_from,
            last_move_to: self.last_move_to,
            in_check: self.in_check,
            error_flash: self.error_flash.clone(),
            error_flash_at: self.error_flash_at,
            pending_promotion: self.pending_promotion,
            clocks_white_ms: self.clocks_white_ms,
            clocks_black_ms: self.clocks_black_ms,
            clocks_active: self.clocks_active,
            captured_white: self.captured_white.clone(),
            captured_black: self.captured_black.clone(),
            my_color: self.my_color,
            side_to_move: self.side_to_move,
            opponent_is_bot: self.opponent_is_bot,
            opponent_name: self.opponent_name.clone(),
            bot_thinking: self.bot_thinking,
            local_bot_active: self.local_bot_active,
            local_bot_legend: self.local_bot_legend.clone(),
            bot_move_rx: None,
            move_history: self.move_history.clone(),
            board_skin: self.board_skin,
            square_typing_file: self.square_typing_file,
            move_input: self.move_input.clone(),
            game_over: self.game_over.clone(),
        }
    }
}

/// Top-level model.
#[derive(Debug, Clone)]
pub struct Model {
    pub screen: Screen,
    pub conn: ConnStatus,
    pub config: Config,
    pub user: Option<User>,
    pub lobby: LobbyModel,
    pub board: BoardModel,
    pub show_help: bool,
    pub error: Option<String>,
    pub error_at: Option<Instant>,
    pub mode: Mode,
    pub should_quit: bool,
}

impl Model {
    pub fn new(config: Config) -> Self {
        let username = config.username.clone();
        let is_offline = config.offline;
        Self {
            screen: if is_offline {
                Screen::Lobby
            } else {
                Screen::Connect
            },
            conn: if is_offline {
                ConnStatus::Offline
            } else {
                ConnStatus::Disconnected
            },
            config,
            user: if is_offline {
                Some(User {
                    user_id: format!("offline-{}", username),
                    username,
                    rating: 1200,
                    games_played: 0,
                    wins: 0,
                    losses: 0,
                    draws: 0,
                    is_bot: false,
                    legend_id: String::new(),
                    style_tag: String::new(),
                })
            } else {
                None
            },
            lobby: LobbyModel::default(),
            board: BoardModel::new(),
            show_help: false,
            error: None,
            error_at: None,
            mode: Mode::default(),
            should_quit: false,
        }
    }

    pub fn connected(&self) -> bool {
        matches!(self.conn, ConnStatus::Online { .. })
    }
}

impl Default for Model {
    fn default() -> Self {
        Self::new(Config {
            server_url: crate::config::FALLBACK_SERVER_URL.to_string(),
            username: String::new(),
            url_source: crate::config::UrlSource::Default,
            ascii: false,
            color: crate::config::ColorChoice::Auto,
            piece_style: crate::config::PieceStyle::Unicode,
            reduced_motion: false,
            version: env!("CARGO_PKG_VERSION").to_string(),
            manual_connect: false,
            offline: false,
            engine: None,
        })
    }
}
