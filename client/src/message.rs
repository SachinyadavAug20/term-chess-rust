//! Messages driving the Elm-style update loop. Every transition of the UI
//! (timer, network, input, command) is represented as a `Msg`.
//! Pure consumers of these messages never perform IO; they only transition
//! the `Model`.

use crate::chess::board::Square;
use crate::protocol::{ServerEvent, User};
use crossterm::event::Event;

/// Input to the update function. Pure consumers of these messages never
/// perform IO; they only transition the `Model`.
#[derive(Debug, Clone)]
pub enum Msg {
    /// Clock tick (250 ms) – game/queue timers advance here.
    Tick,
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
    /// A reconnect attempt is starting (attempt number, ms until next try).
    Reconnecting { attempt: u32, retry_in_ms: u64 },
    /// Raw server event received from the websocket task.
    ServerEvent(ServerEvent),
    /// A UI command completed with an error message.
    Error(String),
    /// Lobby sub-messages.
    Lobby(LobbyMsg),
    /// Board sub-messages.
    Board(BoardMsg),
    /// Clear a transient error flash.
    ClearError,
    /// Toggle the help overlay.
    HelpToggle,
    /// Open the manual pager.
    ManualOpen,
    /// Close the manual pager.
    ManualClose,
    /// Scroll the manual by `delta` lines (positive = down).
    ManualScroll(isize),
    /// Page the manual down.
    ManualPageDown,
    /// Page the manual up.
    ManualPageUp,
    /// Jump to the top of the manual.
    ManualTop,
    /// Jump to the bottom of the manual.
    ManualBottom,
    /// Begin a `/` search in the manual.
    ManualSearchStart,
    /// Type a character into the manual search.
    ManualSearchChar(char),
    /// Backspace in the manual search.
    ManualSearchBackspace,
    /// Cancel the manual search.
    ManualSearchCancel,
    /// Jump to the next search match.
    ManualSearchNext,
    /// Jump to the previous search match.
    ManualSearchPrev,
    /// Open the browser hub.
    BrowserOpen,
    /// Close the browser hub.
    BrowserClose,
    /// Cycle to the next browser tab.
    BrowserNextTab,
    /// Cycle to the previous browser tab.
    BrowserPrevTab,
    /// Select the archive tab.
    BrowserTabArchive,
    /// Select the openings tab.
    BrowserTabOpenings,
    /// Select the gallery tab.
    BrowserTabGallery,
    /// Archive: move selection down.
    ArchiveNext,
    /// Archive: move selection up.
    ArchivePrev,
    /// Open the command palette.
    PaletteOpen,
    /// Close the command palette.
    PaletteClose,
    /// Palette: type a character.
    PaletteChar(char),
    /// Palette: backspace.
    PaletteBackspace,
    /// Palette: delete.
    PaletteDelete,
    /// Palette: move cursor left.
    PaletteLeft,
    /// Palette: move cursor right.
    PaletteRight,
    /// Palette: move selection up.
    PaletteUp,
    /// Palette: move selection down.
    PaletteDown,
    /// Palette: execute selected command.
    PaletteExecute,
    /// Quit confirmation response.
    QuitConfirm { confirmed: bool },
    /// Request to quit the application.
    Quit,
    /// Retry a reconnect immediately (reset backoff).
    ReconnectNow,
}

/// Messages internal to the lobby screen.
#[derive(Debug, Clone)]
pub enum LobbyMsg {
    /// Toggle rated toggle.
    ToggleRated,
    /// Select a time control index.
    SelectTimeControl(usize),
    /// Start quick matchmaking (enters `SearchingQuickMatch`).
    QueueJoin,
    /// Leave the queue (returns to `Browse`).
    QueueLeave,
    /// Create a friend room (enters `FriendRoomHost`).
    CreateFriendRoom,
    /// Join a friend room by code.
    JoinFriendRoom,
    /// Live match counter updated.
    SetLiveMatches(u32),
    /// Move lobby selection down / up (Browse) or legend index (LegendSelect).
    SelectNext,
    SelectPrev,
    /// Cycle the selected time control forward / backward.
    CycleTCNext,
    CycleTCPrev,
    /// Toggle the help overlay.
    ShowHelp,
    /// Enter the Legend selector (`Play vs Legend`).
    EnterLegendSelect,
    /// Return to `Browse` from any sub-mode (`Esc`).
    CancelToBrowse,
    /// Move the legend picker selection down / up (LegendSelect).
    LegendNext,
    LegendPrev,
    /// Toggle the legend play-as colour (LegendSelect).
    TogglePlayColor,
    /// Start a bot match with the selected legend (LegendSelect).
    StartBotMatch,
    /// Open the join-code input (`FriendRoomJoin`).
    EnterFriendRoomJoin,
    /// Update user rating / W-L-D from auth.
    SetUser(User),
}

/// Messages internal to the board screen.
#[derive(Debug, Clone)]
pub enum BoardMsg {
    /// Move cursor by delta (file, rank).
    MoveCursor { dx: i8, dy: i8 },
    /// Jump cursor by 4 squares.
    JumpCursor { dx: i8, dy: i8 },
    /// Select/deselect the square under cursor.
    Select,
    /// Enter a move (confirm selection or execute move).
    Enter,
    /// Flip board orientation.
    Flip,
    /// Type a character into the move input buffer.
    InputChar(char),
    /// Backspace in the move input buffer.
    Backspace,
    /// Submit the move input buffer as a move.
    SubmitInput,
    /// Select a promotion piece.
    Promote(PromoPiece),
    /// Cancel promotion overlay.
    CancelPromotion,
    /// Set legal targets from server sync.
    SetLegalTargets(Vec<Square>),
    /// Apply server board sync (fen, clock, etc.).
    ApplySync {
        fen: String,
        last_move_from: Option<String>,
        last_move_to: Option<String>,
        in_check: bool,
    },
    /// Clear error flash.
    ClearBoardError,
    /// Toggle focus between board and chat.
    ToggleFocus,
    /// Set focus mode explicitly.
    SetFocus(super::model::FocusMode),
    /// Type a character into the chat draft.
    ChatInput(char),
    /// Backspace in the chat draft.
    ChatBackspace,
    /// Send the chat draft.
    ChatSend,
    /// Scroll chat by delta lines.
    ChatScroll(i8),
    /// Open the command palette.
    CommandOpen,
    /// Type a character into the command palette input.
    CommandInput(char),
    /// Backspace in the command palette input.
    CommandBackspace,
    /// Execute the command palette input.
    CommandExecute,
    /// Cancel the command palette (Esc).
    CommandCancel,
    /// Open the resign confirmation overlay.
    Resign,
    /// Confirm or cancel resign.
    ResignConfirm { confirmed: bool },
    /// Show the game over overlay.
    GameOverShown {
        result: String,
        reason: String,
        final_move: Option<String>,
        rating_delta: i32,
    },
    /// Request a rematch.
    Rematch,
    /// Return to lobby from game over.
    LobbyFromGameOver,
    /// Cycle selection to next movable piece of the given kind (p/n/b/r/q/k).
    CyclePiece(char),
    /// Jump cursor to a square typed as file+rank (a-h then 1-8).
    JumpToSquare(Square),
    /// Cycle piece rendering style (block / unicode / ascii).
    CyclePieceStyle,
    /// Cycle to the next board skin.
    CycleSkin,
    /// Toggle the material advantage bar.
    ToggleMaterial,
    /// Cycle to the next legal target square for the selected piece.
    CycleTarget,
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
            BoardMsg::JumpCursor { dx, dy } => write!(f, "JumpCursor({dx},{dy})"),
            BoardMsg::Select => write!(f, "Select"),
            BoardMsg::Enter => write!(f, "Enter"),
            BoardMsg::Flip => write!(f, "Flip"),
            BoardMsg::InputChar(c) => write!(f, "InputChar({c})"),
            BoardMsg::Backspace => write!(f, "Backspace"),
            BoardMsg::SubmitInput => write!(f, "SubmitInput"),
            BoardMsg::Promote(p) => write!(f, "Promote({p:?})"),
            BoardMsg::CancelPromotion => write!(f, "CancelPromotion"),
            BoardMsg::SetLegalTargets(_) => write!(f, "SetLegalTargets(...)"),
            BoardMsg::ApplySync { .. } => write!(f, "ApplySync(...)"),
            BoardMsg::ClearBoardError => write!(f, "ClearBoardError"),
            BoardMsg::ToggleFocus => write!(f, "ToggleFocus"),
            BoardMsg::SetFocus(_) => write!(f, "SetFocus(...)"),
            BoardMsg::ChatInput(c) => write!(f, "ChatInput({c})"),
            BoardMsg::ChatBackspace => write!(f, "ChatBackspace"),
            BoardMsg::ChatSend => write!(f, "ChatSend"),
            BoardMsg::ChatScroll(d) => write!(f, "ChatScroll({d})"),
            BoardMsg::CommandOpen => write!(f, "CommandOpen"),
            BoardMsg::CommandInput(c) => write!(f, "CommandInput({c})"),
            BoardMsg::CommandBackspace => write!(f, "CommandBackspace"),
            BoardMsg::CommandExecute => write!(f, "CommandExecute"),
            BoardMsg::CommandCancel => write!(f, "CommandCancel"),
            BoardMsg::Resign => write!(f, "Resign"),
            BoardMsg::ResignConfirm { confirmed } => write!(f, "ResignConfirm({confirmed})"),
            BoardMsg::GameOverShown { .. } => write!(f, "GameOverShown(...)"),
            BoardMsg::Rematch => write!(f, "Rematch"),
            BoardMsg::LobbyFromGameOver => write!(f, "LobbyFromGameOver"),
            BoardMsg::CyclePiece(c) => write!(f, "CyclePiece({c})"),
            BoardMsg::JumpToSquare(sq) => write!(f, "JumpToSquare({sq})"),
            BoardMsg::CyclePieceStyle => write!(f, "CyclePieceStyle"),
            BoardMsg::CycleSkin => write!(f, "CycleSkin"),
            BoardMsg::ToggleMaterial => write!(f, "ToggleMaterial"),
            BoardMsg::CycleTarget => write!(f, "CycleTarget"),
        }
    }
}
