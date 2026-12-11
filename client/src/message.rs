//! Messages driving the Elm-style update loop. Every transition of the UI
//! (timer, network, input, command) is represented as a `Msg`.
//! Pure consumers of these messages never perform IO; they only transition
//! the `Model`.

use crate::chess::board::Square;
use crate::protocol::{ServerEvent, TimeControl, User};
use crossterm::event::Event;

/// Input to the update function. Pure consumers of these messages never
/// perform IO; they only transition the `Model`.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Clock tick with wall-clock delta (ms) – game/queue timers advance here.
    Tick(u64),
    /// Render tick (60 FPS target) – redraw the screen.
    Render,
    /// A raw terminal event from crossterm.
    Input(Event),
    /// A mouse event from crossterm.
    Mouse(crossterm::event::MouseEvent),
    /// User requested a connection to the configured server.
    Connect,
    /// Websocket connected; auth/handshake complete.
    Connected { user: Option<User> },
    /// Websocket disconnected.
    Disconnected,
    /// Websocket authentication succeeded.
    NetAuthOk { user_id: String, token: String },
    /// Server found a match for us.
    NetMatchFound {
        match_id: String,
        color: String,
        you: User,
        opponent: User,
        time_control: TimeControl,
    },
    /// Authoritative board state from the server.
    NetBoardStateSync(crate::protocol::BoardStateSync),
    /// In-match chat message from the opponent.
    NetChatBroadcast {
        match_id: String,
        user_id: String,
        username: String,
        text: String,
        seq: u64,
        ts: i64,
    },
    /// Server rejected our move.
    NetMoveRejected { match_id: String, reason: String },
    /// Game over from the server.
    NetGameOver {
        match_id: String,
        result: String,
        reason: String,
        winner: String,
    },
    /// Opponent disconnected mid-game.
    NetOpponentDisconnected { grace_ms: u64 },
    /// Raw server event received from the websocket task.
    ServerEvent(ServerEvent),
    /// A UI command completed with an error message.
    Error(String),
    /// Clear a transient error flash.
    ClearError,
    /// Toggle the full-screen help view.
    HelpToggle,
    /// Lobby sub-messages.
    Lobby(LobbyMsg),
    /// Board sub-messages.
    Board(BoardMsg),
    /// Request to quit the application.
    Quit,
    /// Toggle jump-label mode (Space / ; / Esc).
    JumpToggle,
    /// Press a home-row key in jump-label mode.
    JumpKey(char),
    /// Append a character to the direct SAN input buffer.
    SanInput(char),
    /// Backspace in the direct SAN input buffer.
    SanBackspace,
    /// Clear the direct SAN input buffer.
    SanClear,
    /// Execute the buffered direct SAN input.
    SanEnter,
    /// Toggle tactical X-Ray overlay (x).
    XRayToggle,
    /// Cancel queued premove (Esc / right-click).
    PremoveCancel,
    /// Open the full-screen manual pager (? / m / Menu Manual).
    ManualOpen,
    /// Close the manual pager.
    ManualClose,
    /// Scroll the manual pager.
    ManualScroll(ScrollDir),
}

/// Scroll direction for the manual pager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDir {
    Up,
    Down,
    PageUp,
    PageDown,
    Top,
    Bottom,
}

/// Messages internal to the lobby screen.
#[derive(Debug, Clone)]
pub enum LobbyMsg {
    /// Move selection down / up.
    SelectNext,
    SelectPrev,
    /// Cycle the side the local player takes (White / Random / Black).
    ToggleSide,
    /// Cycle the clock forward / backward.
    CycleClockNext,
    CycleClockPrev,
    /// Cycle the board art style (hd / pixel / unicode).
    CycleBoardArt,
    /// Cycle the board skin.
    CycleSkin,
    /// Start the selected match (bot vs legend or Pass & Play).
    StartMatch,
    /// Enter the online multiplayer lobby.
    EnterOnline,
    /// Leave the online lobby back to the main menu.
    LeaveOnline,
    /// Quick match: join the ranked matchmaking queue.
    OnlineQuickMatch,
    /// Quick match: cancel waiting in the queue.
    OnlineCancelQueue,
    /// Create a friend room.
    OnlineCreateRoom,
    /// Join a friend room by code.
    OnlineJoinRoom,
    /// Online lobby: type a character into the room code input.
    OnlineRoomCodeChar(char),
    /// Online lobby: backspace in the room code input.
    OnlineRoomCodeBackspace,
    /// Online lobby: submit the room code (join friend room).
    OnlineRoomCodeSubmit,
    /// Online chat: toggle focus to chat input.
    OnlineChatFocus,
    /// Online chat: clear the chat input buffer.
    OnlineChatClear,
    /// Online chat: send the chat input buffer.
    OnlineChatSend,
    /// Star SachinyadavAug20/term-chess-rust on GitHub (gh CLI or browser fallback).
    StarRepo,
}

/// Messages internal to the board screen.
#[derive(Debug, Clone)]
pub enum BoardMsg {
    /// Move cursor by delta (file, rank).
    MoveCursor { dx: i8, dy: i8 },
    /// Select/deselect the square under cursor.
    Select,
    /// Enter a move (confirm selection or execute move).
    Enter,
    /// Flip board orientation.
    Flip,
    /// Type a character into the square-typing buffer.
    InputChar(char),
    /// Backspace in the square-typing buffer.
    Backspace,
    /// Select a promotion piece.
    Promote(PromoPiece),
    /// Cancel promotion overlay.
    CancelPromotion,
    /// Open the resign confirmation card.
    Resign,
    /// Confirm or cancel resign.
    ResignConfirm { confirmed: bool },
    /// Show the game over state.
    GameOverShown {
        result: String,
        reason: String,
        final_move: Option<String>,
    },
    /// Request a rematch.
    Rematch,
    /// Undo the last move(s): 1 ply in Pass & Play, 2 plies (a full turn) vs
    /// an offline bot while the game is ongoing.
    Undo,
    /// Return to the lobby from game over.
    LobbyFromGameOver,
    /// Cycle piece rendering style (hd / pixel / unicode).
    CyclePieceStyle,
    /// Cycle to the next board skin.
    CycleSkin,
    /// Cycle to the next legal target square for the selected piece.
    CycleTarget,
    /// Jump cursor to a square typed as file+rank (a-h then 1-8).
    JumpToSquare(Square),
}

/// Promotion piece kind for UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromoPiece {
    Queen,
    Rook,
    Bishop,
    Knight,
}

impl std::fmt::Display for BoardMsg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoardMsg::MoveCursor { dx, dy } => write!(f, "MoveCursor({dx},{dy})"),
            BoardMsg::Select => write!(f, "Select"),
            BoardMsg::Enter => write!(f, "Enter"),
            BoardMsg::Flip => write!(f, "Flip"),
            BoardMsg::InputChar(c) => write!(f, "InputChar({c})"),
            BoardMsg::Backspace => write!(f, "Backspace"),
            BoardMsg::Promote(p) => write!(f, "Promote({p:?})"),
            BoardMsg::CancelPromotion => write!(f, "CancelPromotion"),
            BoardMsg::Resign => write!(f, "Resign"),
            BoardMsg::ResignConfirm { confirmed } => {
                write!(f, "ResignConfirm({confirmed})")
            }
            BoardMsg::GameOverShown { .. } => write!(f, "GameOverShown(...)"),
            BoardMsg::Rematch => write!(f, "Rematch"),
            BoardMsg::Undo => write!(f, "Undo"),
            BoardMsg::LobbyFromGameOver => write!(f, "LobbyFromGameOver"),
            BoardMsg::CyclePieceStyle => write!(f, "CyclePieceStyle"),
            BoardMsg::CycleSkin => write!(f, "CycleSkin"),
            BoardMsg::CycleTarget => write!(f, "CycleTarget"),
            BoardMsg::JumpToSquare(sq) => write!(f, "JumpToSquare({sq})"),
        }
    }
}
