//! Messages driving the Elm-style update loop. Every transition of the UI
//! (timer, network, input, command) is represented as a `Msg`.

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
    /// User requested a connection to the configured server.
    Connect,
    /// Websocket connected; auth/handshake complete.
    Connected { user: Option<User> },
    /// Websocket disconnected.
    Disconnected,
    /// A reconnect attempt is starting (attempt number).
    Reconnecting { attempt: u32 },
    /// Raw server event received from the websocket task.
    ServerEvent(ServerEvent),
    /// A UI command completed with an error message.
    Error(String),
    /// Lobby sub-messages.
    Lobby(LobbyMsg),
    /// Clear a transient error flash.
    ClearError,
    /// Toggle the help overlay.
    HelpToggle,
    /// Quit confirmation response.
    QuitConfirm { confirmed: bool },
    /// Request to quit the application.
    Quit,
}

/// Messages internal to the lobby screen.
#[derive(Debug, Clone)]
pub enum LobbyMsg {
    /// Toggle rated toggle.
    ToggleRated,
    /// Select a time control index.
    SelectTimeControl(usize),
    /// Start quick matchmaking.
    QueueJoin,
    /// Leave the queue.
    QueueLeave,
    /// Create a friend room.
    CreateFriendRoom,
    /// Join a friend room by code.
    JoinFriendRoom,
    /// Edit the join-code text buffer.
    EditJoinCode(String),
    /// Live match counter updated.
    SetLiveMatches(u32),
    /// Update user rating / W-L-D from auth.
    SetUser(User),
}
