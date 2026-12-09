//! The UI model. `update` transitions this; `view` renders it. ui modules
//! never mutate `Model` directly.

use crate::chess::board::{Board, Color, PieceKind, Square};
use crate::chess::input::MoveCandidate;
use crate::config::Config;
use crate::protocol::{TimeControl, User};
use crate::ui::anim::splash::SplashModel;
use crate::ui::theme::BoardSkin;
use std::collections::VecDeque;
use std::time::Instant;

/// Top-level screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Lobby,
    Match,
    Browser,
}

/// Input mode for the current screen (Neovim-style statusline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    Command,
}

/// Connection lifecycle state — the single source of truth for every
/// connection indicator (header pill, body hints, footer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnStatus {
    Offline,
    Connecting,
    Online { username: String, rating: i32 },
    Reconnecting { attempt: u32, retry_in_s: u64 },
    Disconnected,
}

/// Which side the local player takes in a Legend match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayColor {
    #[default]
    White,
    Random,
    Black,
}

/// Mutually exclusive lobby action state. Entering any sub-mode cleanly
/// cancels the previous one; `Esc` always returns to `Browse`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyMode {
    Browse,
    SearchingQuickMatch {
        elapsed_s: u64,
    },
    LegendSelect {
        selected_idx: usize,
        play_as: PlayColor,
    },
    FriendRoomHost {
        code: String,
    },
    FriendRoomJoin {
        input: String,
        error: Option<String>,
    },
}

#[allow(clippy::derivable_impls)]
impl Default for LobbyMode {
    fn default() -> Self {
        LobbyMode::Browse
    }
}

/// A persisted friend room (server payload).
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
    /// Start of the current quick-match search, used to derive elapsed time.
    pub queue_start: Option<Instant>,
    /// Mutually exclusive lobby action state.
    pub mode: LobbyMode,
    /// Currently selected lobby menu item (Browse).
    pub selected: LobbyItem,
    pub live_matches: u32,
    pub show_help: bool,
    pub show_quit_confirm: bool,
    pub error: Option<String>,
    pub error_at: Option<Instant>,
}

/// A single lobby menu item, shared between `update.rs` and `ui/lobby.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LobbyItem {
    #[default]
    QuickMatch,
    PlayVsLegend,
    CreateFriendRoom,
    JoinFriendRoom,
}

impl LobbyItem {
    /// All four lobby items in menu order.
    pub const ALL: [LobbyItem; 4] = [
        LobbyItem::QuickMatch,
        LobbyItem::PlayVsLegend,
        LobbyItem::CreateFriendRoom,
        LobbyItem::JoinFriendRoom,
    ];

    /// Display label for the item.
    pub fn label(&self) -> &'static str {
        match self {
            LobbyItem::QuickMatch => "Quick Match",
            LobbyItem::PlayVsLegend => "Play vs Legend",
            LobbyItem::CreateFriendRoom => "Create Friend Room",
            LobbyItem::JoinFriendRoom => "Join Friend Room",
        }
    }

    /// Move to the next item, wrapping around.
    pub fn next(&self) -> Self {
        let idx = *self as usize;
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// Move to the previous item, wrapping around.
    pub fn prev(&self) -> Self {
        let idx = *self as usize;
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    /// The index of this item (0-based).
    pub fn index(self) -> usize {
        self as usize
    }
}

impl Default for LobbyModel {
    fn default() -> Self {
        let time_controls = vec![
            TimeControl {
                initial_ms: 1_200_000,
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
            queue_start: None,
            mode: LobbyMode::default(),
            selected: LobbyItem::default(),
            live_matches: 0,
            show_help: false,
            show_quit_confirm: false,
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

/// Focus mode for the match screen: board input, chat composition, or command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusMode {
    #[default]
    Board,
    Chat,
    Command,
}

/// Legend champions available for "Play vs Legend": (id, name, tag).
pub const LEGENDS: &[(&str, &str, &str)] = &[
    ("carlsen", "Magnus Carlsen", "The Universal Grinder"),
    ("tal", "Mikhail Tal", "The Magician from Riga"),
    ("karpov", "Anatoly Karpov", "The Boa Constrictor"),
    ("fischer", "Bobby Fischer", "Classical Precision"),
    ("anand", "Viswanathan Anand", "The Lightning Kid"),
    ("morphy", "Paul Morphy", "The Pride of New Orleans"),
];

/// A single chat message.
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub id: u64,
    pub user: Option<String>,
    pub text: String,
    pub system: bool,
    pub timestamp: Instant,
}

/// Chat screen state with 200-message ring buffer.
#[derive(Debug, Clone, Default)]
pub struct ChatModel {
    pub messages: VecDeque<ChatMessage>,
    pub draft: String,
    pub scroll_offset: usize,
    pub unread_count: u32,
    pub at_bottom: bool,
}

const CHAT_RING_SIZE: usize = 200;

impl ChatModel {
    pub fn new() -> Self {
        Self {
            messages: VecDeque::with_capacity(CHAT_RING_SIZE),
            draft: String::new(),
            scroll_offset: 0,
            unread_count: 0,
            at_bottom: true,
        }
    }

    pub fn push(&mut self, msg: ChatMessage) {
        if self.messages.len() >= CHAT_RING_SIZE {
            self.messages.pop_front();
        }
        self.messages.push_back(msg);
        if self.at_bottom {
            self.scroll_offset = 0;
        } else {
            self.unread_count += 1;
        }
    }
}

/// Game over state.
#[derive(Debug, Clone, Default)]
pub struct GameOverModel {
    pub result: String,
    pub reason: String,
    pub final_move: Option<String>,
    pub rating_delta: i32,
    pub shown: bool,
}

/// Resign confirmation state.
#[derive(Debug, Clone, Default)]
pub struct ResignConfirmModel {
    pub shown: bool,
}

/// Command palette state.
#[derive(Debug, Clone, Default)]
pub struct CommandPaletteModel {
    pub open: bool,
    pub input: String,
    pub error: Option<String>,
}

/// A single visual animation event emitted by the pure update loop.
///
/// The runtime drains these after each update and turns them into
/// `tachyonfx` effects. Keeping them as plain data preserves update purity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimEvent {
    /// A piece landed from `from` to `to` (landing glow + glide slide).
    Move {
        from: Square,
        to: Square,
        kind: PieceKind,
        color: Color,
    },
    /// A capture happened on `sq` of material `value` (burst + badge).
    Capture { sq: Square, value: u32 },
    /// The side to move is in check; `sq` is the checked king.
    Check { sq: Square },
    /// A castle moved the king and rook.
    Castle { king: Square, rook: Square },
    /// A pawn promoted on `sq`.
    Promotion { sq: Square },
    /// A modal was opened (entrance animation).
    Modal,
    /// The game ended (checkmate / stalemate / time); triggers the header.
    GameOver,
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
    pub pending_move: Option<MoveCandidate>,
    pub error_flash: Option<String>,
    pub error_flash_at: Option<Instant>,
    pub move_input: String,
    pub promotion_overlay: bool,
    pub clocks_white_ms: i32,
    pub clocks_black_ms: i32,
    pub clocks_active: Color,
    pub captured_white: Vec<PieceKind>,
    pub captured_black: Vec<PieceKind>,
    pub history_ply: i32,
    pub my_color: Option<Color>,
    pub side_to_move: Color,
    // Opponent info when playing a bot, for the [BOT · Name] badge.
    pub opponent_is_bot: bool,
    pub opponent_name: String,
    pub opponent_style: String,
    /// True while it is the bot's turn (thinking indicator).
    pub bot_thinking: bool,
    /// Receiver for the non-blocking offline bot's chosen move (None when not searching).
    pub bot_move_rx: Option<std::sync::mpsc::Receiver<MoveCandidate>>,
    /// Set when playing a local offline bot match.
    pub local_bot_active: bool,
    /// The legend the local bot is playing as.
    pub local_bot_legend: String,
    /// Move history in SAN/UCI notation (empty until moves are played).
    pub move_history: Vec<String>,
    /// Move flash animation state (from/to squares + start time).
    pub move_flash_from: Option<Square>,
    pub move_flash_to: Option<Square>,
    pub move_flash_at: Option<Instant>,
    /// Square-typing state: first char (file) typed while waiting for rank.
    pub square_typing_file: Option<char>,
    /// Active board skin (cycled with `s`).
    pub board_skin: BoardSkin,
    /// Whether the 1-column material advantage bar is visible (`E`).
    pub show_material: bool,
    /// Zen Mode: hides the right sidebar so the board fills full width (`z`).
    pub zen_mode: bool,
    /// Brief capture badge: (capturing colour, material value, when).
    pub capture_badge: Option<(Color, u32, Instant)>,
    /// Snapshot of the FEN after each ply (index 0 = start position), used for
    /// post-game move scrubbing / review.
    pub position_history: Vec<String>,
    /// Post-game review mode: user is scrubbing historical plies instead of
    /// watching the live position.
    pub review_mode: bool,
    /// Current ply being reviewed (0 .. position_history.len()-1).
    pub review_ply: i32,
    /// Visual effects queued by `update`, drained by the runtime.
    pub anim_events: Vec<AnimEvent>,
    // Match-level overlay states
    pub focus: FocusMode,
    pub chat: ChatModel,
    pub command: CommandPaletteModel,
    pub resign_confirm: ResignConfirmModel,
    pub game_over: GameOverModel,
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
            pending_move: None,
            error_flash: None,
            error_flash_at: None,
            move_input: String::new(),
            promotion_overlay: false,
            clocks_white_ms: 180_000,
            clocks_black_ms: 180_000,
            clocks_active: Color::White,
            captured_white: Vec::new(),
            captured_black: Vec::new(),
            history_ply: 0,
            my_color: None,
            side_to_move: Color::White,
            opponent_is_bot: false,
            opponent_name: String::new(),
            opponent_style: String::new(),
            bot_thinking: false,
            bot_move_rx: None,
            local_bot_active: false,
            local_bot_legend: String::new(),
            move_history: Vec::new(),
            move_flash_from: None,
            move_flash_to: None,
            move_flash_at: None,
            square_typing_file: None,
            board_skin: BoardSkin::default(),
            show_material: true,
            zen_mode: false,
            capture_badge: None,
            position_history: vec![
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string()
            ],
            review_mode: false,
            review_ply: 0,
            anim_events: Vec::new(),
            focus: FocusMode::Board,
            chat: ChatModel::new(),
            command: CommandPaletteModel::default(),
            resign_confirm: ResignConfirmModel::default(),
            game_over: GameOverModel::default(),
        }
    }

    pub fn board(&self) -> Board {
        crate::chess::board::parse_fen(&self.fen).unwrap_or_default()
    }

    /// The FEN to render: the historical snapshot when reviewing a past ply,
    /// otherwise the live position.
    pub fn display_fen(&self) -> &str {
        if self.review_mode {
            let idx = self
                .review_ply
                .clamp(0, self.position_history.len() as i32 - 1) as usize;
            &self.position_history[idx]
        } else {
            &self.fen
        }
    }

    /// The board to render during review or live play.
    pub fn display_board(&self) -> Board {
        crate::chess::board::parse_fen(self.display_fen()).unwrap_or_default()
    }
}

// Clone manually: `bot_move_rx` (an mpsc::Receiver) is not Clone, so it is
// reset to None on copy. Callers that need the receiver must re-create it.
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
            pending_move: self.pending_move.clone(),
            error_flash: self.error_flash.clone(),
            error_flash_at: self.error_flash_at,
            move_input: self.move_input.clone(),
            promotion_overlay: self.promotion_overlay,
            clocks_white_ms: self.clocks_white_ms,
            clocks_black_ms: self.clocks_black_ms,
            clocks_active: self.clocks_active,
            captured_white: self.captured_white.clone(),
            captured_black: self.captured_black.clone(),
            history_ply: self.history_ply,
            my_color: self.my_color,
            side_to_move: self.side_to_move,
            opponent_is_bot: self.opponent_is_bot,
            opponent_name: self.opponent_name.clone(),
            opponent_style: self.opponent_style.clone(),
            bot_thinking: self.bot_thinking,
            bot_move_rx: None,
            local_bot_active: self.local_bot_active,
            local_bot_legend: self.local_bot_legend.clone(),
            move_history: self.move_history.clone(),
            move_flash_from: self.move_flash_from,
            move_flash_to: self.move_flash_to,
            move_flash_at: self.move_flash_at,
            square_typing_file: self.square_typing_file,
            board_skin: self.board_skin,
            show_material: self.show_material,
            zen_mode: self.zen_mode,
            capture_badge: self.capture_badge,
            position_history: self.position_history.clone(),
            review_mode: self.review_mode,
            review_ply: self.review_ply,
            anim_events: self.anim_events.clone(),
            focus: self.focus,
            chat: self.chat.clone(),
            command: self.command.clone(),
            resign_confirm: self.resign_confirm.clone(),
            game_over: self.game_over.clone(),
        }
    }
}

impl Default for Board {
    fn default() -> Self {
        crate::chess::board::parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
            .unwrap()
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
    /// Input mode for the Neovim-style statusline.
    pub mode: Mode,
    /// Set to true when the user requests an exit (Ctrl+C / `q` on connect).
    /// The runtime breaks out of the render loop and restores the terminal.
    pub should_quit: bool,
    /// Startup ASCII splash state. Skipped instantly when `--no-splash` or
    /// `--reduced-motion` is active.
    pub splash: SplashModel,
    /// In-TUI manual pager state.
    pub manual: crate::ui::manual::ManualModel,
    /// Browser hub state.
    pub browser: crate::ui::browser::BrowserModel,
    /// Command palette state.
    pub palette: crate::ui::palette::PaletteModel,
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
            splash: SplashModel::default(),
            manual: crate::ui::manual::ManualModel::default(),
            browser: crate::ui::browser::BrowserModel::default(),
            palette: crate::ui::palette::PaletteModel::default(),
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
            no_splash: false,
            engine: None,
        })
    }
}
