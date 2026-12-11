//! The UI model. `update` transitions this; `view` renders it. ui modules
//! never mutate `Model` directly.

use crate::chess::board::{Color, PieceKind, Square};
use crate::chess::input::MoveCandidate;
use crate::config::Config;
use crate::protocol::{TimeControl, User};
use crate::ui::theme::BoardSkin;
use shakmaty::zobrist::{Zobrist64, ZobristHash};
use shakmaty::{Chess, EnPassantMode};
use std::collections::HashMap;
use std::time::Instant;

/// Top-level screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Lobby,
    OnlineLobby,
    OnlineMatch,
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

/// The offline opponents offered from the lobby, plus Pass & Play.
pub const OPPONENTS: &[(&str, &str, i32)] = &[
    ("easy", "Easy", 700),
    ("medium", "Medium", 1150),
    ("hard", "Hard", 1600),
    ("master", "Master", 2000),
];

/// Pass & Play slot index into `OPPONENTS` (== OPPONENTS.len()).
pub const PASS_AND_PLAY: usize = 4;

/// Home-row key labels for jump-mode piece selection (stage 1).
pub const JUMP_PIECE_KEYS: &[char] = &[
    'a', 's', 'd', 'f', 'j', 'k', 'l', 'g', 'h', 'w', 'e', 'r', 'u', 'i', 'o', 'p',
];

/// Home-row key labels for jump-mode target selection (stage 2).
pub const JUMP_TARGET_KEYS: &[char] = &[
    'a', 's', 'd', 'f', 'j', 'k', 'l', 'g', 'h', 'w', 'e', 'r', 'u', 'i', 'o', 'p', 'z', 'x', 'c',
    'v', 'b', 'n', 'm', 'q', 't', 'y',
];

/// Selectable lobby menu rows: Easy, Medium, Hard, Master, Pass & Play,
/// Manual, Star Repo, Online. All 8 rows are now selectable.
pub const LOBBY_SELECTABLE: usize = 8;

/// Index of the Manual row (direct hotkey `6`).
pub const MANUAL_ROW: usize = 5;

/// Index of the Star Repo row (direct hotkey `g`).
pub const STAR_REPO_ROW: usize = 6;

/// Index of the Online row (direct hotkey `8`).
pub const ONLINE_ROW: usize = 7;

/// Total rows rendered in the lobby menu (all selectable).
pub const LOBBY_ROWS: usize = 8;

/// Board art styles cycled with `v` in the lobby menu.
pub const BOARD_ARTS: &[&str] = &["hd", "pixel", "unicode"];

/// Available clocks in the lobby menu.
pub const CLOCKS: &[TimeControl] = &[
    TimeControl {
        initial_ms: 300_000,
        increment_ms: 0,
    }, // 5+0
    TimeControl {
        initial_ms: 600_000,
        increment_ms: 0,
    }, // 10+0
    TimeControl {
        initial_ms: 180_000,
        increment_ms: 2000,
    }, // 3+2
];

/// No-clock slot index into `CLOCKS`.
pub const NO_CLOCK: usize = 3;

/// Lobby screen state.
#[derive(Debug, Clone)]
pub struct LobbyModel {
    /// Index into `OPPONENTS` (`PASS_AND_PLAY` = Pass & Play).
    pub selected: usize,
    /// Side the local player takes (White / Random / Black).
    pub side: PlayColor,
    /// Index into `CLOCKS` (`NO_CLOCK` = none). Defaults to 1 (10+0).
    pub clock_idx: usize,
    /// Index into `BOARD_ARTS` (hd / pixel / unicode), cycled with `v`.
    pub board_art_idx: usize,
}

impl Default for LobbyModel {
    fn default() -> Self {
        Self {
            selected: 0,
            side: PlayColor::default(),
            clock_idx: 1, // 10+0
            board_art_idx: 0,
        }
    }
}

/// Online lobby screen state.
#[derive(Debug, Clone, Default)]
pub struct OnlineLobbyModel {
    /// 0 = main menu, 1 = quick match queue, 2 = create friend room,
    /// 3 = join friend room input.
    pub sub_view: u8,
    /// Elapsed seconds since joining the quick-match queue.
    pub queue_elapsed_s: u64,
    /// 6-char friend room code being entered.
    pub room_code: String,
    /// 6-char room code displayed after creating a room.
    pub my_room_code: Option<String>,
    /// Connection status text.
    pub status: String,
    /// Error message shown transiently.
    pub error: Option<String>,
}

/// Online match screen state.
#[derive(Debug, Clone)]
pub struct OnlineMatchModel {
    pub match_id: String,
    pub my_color: Color,
    pub opponent: crate::protocol::User,
    pub fen: String,
    pub turn: String,
    pub white_ms: i32,
    pub black_ms: i32,
    pub status: String,
    pub last_move: Option<String>,
    pub is_check: bool,
    pub chat: Vec<ChatEntry>,
    pub chat_input: String,
    pub chat_focus: bool,
    pub my_rating: i32,
    pub opponent_rating: i32,
}

impl Default for OnlineMatchModel {
    fn default() -> Self {
        Self {
            match_id: String::new(),
            my_color: Color::White,
            opponent: crate::protocol::User {
                user_id: String::new(),
                username: String::new(),
                rating: 0,
                games_played: 0,
                wins: 0,
                losses: 0,
                draws: 0,
                is_bot: false,
                legend_id: String::new(),
                style_tag: String::new(),
            },
            fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string(),
            turn: "white".to_string(),
            white_ms: 300_000,
            black_ms: 300_000,
            status: "in_progress".to_string(),
            last_move: None,
            is_check: false,
            chat: Vec::new(),
            chat_input: String::new(),
            chat_focus: false,
            my_rating: 1200,
            opponent_rating: 1200,
        }
    }
}

/// A single in-match chat message.
#[derive(Debug, Clone)]
pub struct ChatEntry {
    pub sender: String,
    pub text: String,
    pub ts: i64,
}

/// Terminal game state. `None` while the game is live.
#[derive(Debug, Clone, Default)]
pub struct GameOverModel {
    pub result: String,
    pub reason: String,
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
    pub error_flash: Option<String>,
    pub error_flash_at: Option<Instant>,
    pub pending_promotion: Option<(Square, Square)>,
    pub clocks_white_ms: i32,
    pub clocks_black_ms: i32,
    pub clocks_active: Color,
    /// Increment (ms) added to the moving side's clock after each move.
    pub increment_ms: i32,
    pub captured_white: Vec<PieceKind>,
    pub captured_black: Vec<PieceKind>,
    pub my_color: Option<Color>,
    pub side_to_move: Color,
    pub opponent_is_bot: bool,
    pub opponent_name: String,
    pub bot_thinking: bool,
    pub local_bot_active: bool,
    pub local_bot_legend: String,
    pub bot_move_rx: Option<std::sync::mpsc::Receiver<MoveCandidate>>,
    /// Move history in SAN.
    pub move_history: Vec<String>,
    /// Position history (start + after every move) for undo and draw detection.
    pub position_history: Vec<Chess>,
    /// Zobrist hash history (start + after every move) for threefold repetition.
    pub zobrist_history: Vec<u64>,
    pub board_skin: BoardSkin,
    pub square_typing_file: Option<char>,
    pub move_input: String,
    /// SAN typing buffer for direct SAN entry (Phase 2).
    pub san_input: String,
    /// Jump-label mode state (Phase 1).
    pub jump_mode: bool,
    /// Jump stage: 0 = idle, 1 = selecting piece, 2 = selecting target.
    pub jump_stage: u8,
    /// Currently selected piece square in jump mode stage 1.
    pub jump_selected_square: Option<Square>,
    /// Home-row key → square mapping for piece selection (stage 1).
    pub jump_piece_map: Vec<(char, Square)>,
    /// Home-row key → square mapping for target selection (stage 2).
    pub jump_target_map: Vec<(char, Square)>,
    /// Tactical X-Ray overlay toggle (Phase 3).
    pub show_xray: bool,
    /// Coach whisper message shown after undo (Phase 4).
    pub coach_whisper: Option<String>,
    /// Keyboard premove queue while bot is thinking (Phase 5).
    pub queued_premove: Option<Premove>,
    /// Coach advice computed on a background worker, parallel to
    /// `move_history` (`None` = advice not yet computed for that ply).
    pub coach_advice: Vec<Option<MoveAdvice>>,
    /// Receiver for the in-flight coach advice computation (reset to None on
    /// clone, mirroring `bot_move_rx`).
    pub coach_rx: Option<std::sync::mpsc::Receiver<MoveAdvice>>,
    /// Index into `move_history`/`coach_advice` the in-flight advice belongs to.
    pub coach_pending_index: usize,
    /// Full-screen manual pager open state.
    pub show_manual: bool,
    /// Manual pager scroll offset (line count).
    pub manual_scroll: u16,
    pub game_over: Option<GameOverModel>,
}

/// Lightweight premove: from/to squares plus SAN label.
#[derive(Debug, Clone)]
pub struct Premove {
    pub from: Square,
    pub to: Square,
    pub san: String,
}

/// Engine advice computed on a background worker for the coach whisper.
#[derive(Debug, Clone)]
pub struct MoveAdvice {
    pub played_san: String,
    pub best_san: String,
    pub cpl: i32,
    pub tip: &'static str,
}

impl BoardModel {
    pub fn new() -> Self {
        let start_engine = crate::chess::engine::Engine::new();
        let start_zobrist = start_engine
            .pos
            .zobrist_hash::<Zobrist64>(EnPassantMode::Legal)
            .0;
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
            increment_ms: 0,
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
            position_history: vec![start_engine.pos.clone()],
            zobrist_history: vec![start_zobrist],
            board_skin: BoardSkin::default(),
            square_typing_file: None,
            move_input: String::new(),
            san_input: String::new(),
            jump_mode: false,
            jump_stage: 0,
            jump_selected_square: None,
            jump_piece_map: Vec::new(),
            jump_target_map: Vec::new(),
            show_xray: false,
            coach_whisper: None,
            queued_premove: None,
            coach_advice: Vec::new(),
            coach_rx: None,
            coach_pending_index: 0,
            show_manual: false,
            manual_scroll: 0,
            game_over: None,
        }
    }

    pub fn board(&self) -> crate::chess::board::Board {
        crate::chess::board::parse_fen(&self.fen).unwrap_or_default()
    }

    pub fn my_turn(&self) -> bool {
        self.game_over.is_none()
            && self.my_color.is_some()
            && self.side_to_move == self.my_color.unwrap()
    }

    pub fn material_lead(&self, color: Color) -> i32 {
        let engine = crate::chess::engine::Engine::from_fen_or_start(&self.fen);
        let bal = engine.material_balance();
        match color {
            Color::White => bal,
            Color::Black => -bal,
        }
    }
}

// Clone manually: `bot_move_rx` / `cpl_worker_rx` (mpsc::Receiver) is not
// Clone, so it is reset to None on copy.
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
            increment_ms: self.increment_ms,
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
            position_history: self.position_history.clone(),
            zobrist_history: self.zobrist_history.clone(),
            board_skin: self.board_skin,
            square_typing_file: self.square_typing_file,
            move_input: self.move_input.clone(),
            san_input: self.san_input.clone(),
            jump_mode: self.jump_mode,
            jump_stage: self.jump_stage,
            jump_selected_square: self.jump_selected_square,
            jump_piece_map: self.jump_piece_map.clone(),
            jump_target_map: self.jump_target_map.clone(),
            show_xray: self.show_xray,
            coach_whisper: self.coach_whisper.clone(),
            queued_premove: self.queued_premove.clone(),
            coach_advice: self.coach_advice.clone(),
            coach_rx: None,
            coach_pending_index: self.coach_pending_index,
            show_manual: self.show_manual,
            manual_scroll: self.manual_scroll,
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
    pub online_lobby: OnlineLobbyModel,
    pub online_match: Option<OnlineMatchModel>,
    pub board: BoardModel,
    pub show_help: bool,
    pub error: Option<String>,
    pub error_at: Option<Instant>,
    pub mode: Mode,
    pub should_quit: bool,
    /// Whether the user has starred SachinyadavAug20/term-chess-rust on GitHub.
    pub starred: bool,
    /// Transient notice shown in the lobby hint strip after starring (cleared
    /// when moving to another menu row).
    pub lobby_notice: Option<String>,
}

impl Model {
    pub fn new(config: Config) -> Self {
        let username = config.username.clone();
        // Always boot straight into the offline Main Menu. `--offline` is
        // accepted as a harmless no-op; no WebSocket is ever dialed on startup.
        Self {
            screen: Screen::Lobby,
            conn: ConnStatus::Offline,
            config,
            user: Some(User {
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
            }),
            lobby: LobbyModel::default(),
            online_lobby: OnlineLobbyModel::default(),
            online_match: None,
            board: BoardModel::new(),
            show_help: false,
            error: None,
            error_at: None,
            mode: Mode::default(),
            should_quit: false,
            starred: false,
            lobby_notice: None,
        }
    }

    pub fn connected(&self) -> bool {
        matches!(self.conn, ConnStatus::Online { .. })
    }

    /// Apply persisted user preferences to the lobby/board model. CLI flags
    /// take precedence; this only fills in values the user previously saved.
    /// Unknown or unparseable values are ignored silently.
    pub fn apply_prefs(&mut self, prefs: &HashMap<String, String>) {
        if let Some(v) = prefs.get("skin") {
            if let Some(skin) = BoardSkin::ALL
                .iter()
                .find(|s| s.name().eq_ignore_ascii_case(v))
            {
                self.board.board_skin = *skin;
            }
        }
        if let Some(v) = prefs.get("clock") {
            if let Ok(idx) = v.parse::<usize>() {
                if idx <= NO_CLOCK {
                    self.lobby.clock_idx = idx;
                }
            }
        }
        if let Some(v) = prefs.get("difficulty") {
            let idx = match v.as_str() {
                "easy" => 0,
                "medium" => 1,
                "hard" => 2,
                "master" => 3,
                "pass" | "pass_and_play" | "pass & play" => PASS_AND_PLAY,
                _ => {
                    if let Ok(i) = v.parse::<usize>() {
                        if i <= PASS_AND_PLAY {
                            i
                        } else {
                            return;
                        }
                    } else {
                        return;
                    }
                }
            };
            self.lobby.selected = idx;
        }
        if let Some(v) = prefs.get("side") {
            self.lobby.side = match v.as_str() {
                "white" => PlayColor::White,
                "random" => PlayColor::Random,
                "black" => PlayColor::Black,
                _ => self.lobby.side,
            };
        }
        if let Some(v) = prefs.get("starred") {
            self.starred = v == "true";
        }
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
