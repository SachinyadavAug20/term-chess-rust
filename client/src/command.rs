//! Commands returned by the pure update function. The runtime (App) executes
//! these and translates their results back into `Msg`s. Commands perform IO;
//! `update` never does.

use crate::config::Config;
use crate::protocol::{ClientMsg, Envelope, ServerEvent};

/// An IO command. Variants are executed by `App`; none mutate the `Model`
/// directly — results flow back as `Msg`s through the inbound channel.
#[derive(Debug)]
pub enum Cmd {
    /// No operation.
    None,
    /// Open a websocket connection to `url`, sending `Auth` once connected.
    Connect { url: String, config: Config },
    /// Send a serialized client message over the socket.
    Send(ClientMsg),
    /// Close the socket cleanly.
    Close,
    /// Persist the session token to disk.
    PersistToken { token: String },
    /// Load the persisted session token.
    LoadToken,
    /// Store the current match ID for resume-on-reconnect.
    SetMatchId(String),
    /// Print config and exit (handled in main before the loop starts).
    ShowConfig,
}

/// A serialized outgoing message ready for the websocket task.
#[derive(Debug)]
pub struct Outbound {
    pub envelope: Envelope,
}

impl Outbound {
    pub fn from_client_msg(msg: ClientMsg, id: String) -> Result<Self, serde_json::Error> {
        let envelope = Envelope {
            v: crate::protocol::VERSION,
            id: Some(id),
            kind: msg.kind().to_string(),
            payload: msg.payload_value()?,
            ts: None,
        };
        Ok(Self { envelope })
    }
}

// Provide a `kind` accessor on ClientMsg by mirroring the server-side strings.
impl ClientMsg {
    pub fn kind(&self) -> String {
        match self {
            ClientMsg::Hello(_) => "hello".to_string(),
            ClientMsg::Auth(_) => "auth".to_string(),
            ClientMsg::QueueJoin(_) => "queue_join".to_string(),
            ClientMsg::CreateFriendRoom(_) => "create_friend_room".to_string(),
            ClientMsg::JoinFriendRoom(_) => "join_friend_room".to_string(),
            ClientMsg::MakeMove(_) => "make_move".to_string(),
            ClientMsg::SendChat(_) => "send_chat".to_string(),
            ClientMsg::Resign(_) => "resign".to_string(),
            ClientMsg::QueueLeave(_) => "queue_leave".to_string(),
            ClientMsg::ResumeMatch(_) => "resume_match".to_string(),
            ClientMsg::RequestDraw(_) => "request_draw".to_string(),
            ClientMsg::AcceptDraw(_) => "accept_draw".to_string(),
            ClientMsg::DeclineDraw(_) => "decline_draw".to_string(),
            ClientMsg::Spectate(_) => "spectate".to_string(),
            ClientMsg::CreateBotMatch(_) => "create_bot_match".to_string(),
            ClientMsg::Ping(_) => "ping".to_string(),
            ClientMsg::Unknown { kind, .. } => kind.clone(),
        }
    }

    /// Serialize only the inner variant payload as a flat JSON `Value`, matching
    /// the wire format the Go server expects (no external enum tag).
    pub fn payload_value(&self) -> Result<serde_json::Value, serde_json::Error> {
        match self {
            ClientMsg::Hello(m) => serde_json::to_value(m),
            ClientMsg::Auth(m) => serde_json::to_value(m),
            ClientMsg::QueueJoin(m) => serde_json::to_value(m),
            ClientMsg::CreateFriendRoom(m) => serde_json::to_value(m),
            ClientMsg::JoinFriendRoom(m) => serde_json::to_value(m),
            ClientMsg::MakeMove(m) => serde_json::to_value(m),
            ClientMsg::SendChat(m) => serde_json::to_value(m),
            ClientMsg::Resign(m) => serde_json::to_value(m),
            ClientMsg::QueueLeave(m) => serde_json::to_value(m),
            ClientMsg::ResumeMatch(m) => serde_json::to_value(m),
            ClientMsg::RequestDraw(m) => serde_json::to_value(m),
            ClientMsg::AcceptDraw(m) => serde_json::to_value(m),
            ClientMsg::DeclineDraw(m) => serde_json::to_value(m),
            ClientMsg::Spectate(m) => serde_json::to_value(m),
            ClientMsg::CreateBotMatch(m) => serde_json::to_value(m),
            ClientMsg::Ping(m) => serde_json::to_value(m),
            ClientMsg::Unknown { kind: _, payload } => Ok(payload.clone()),
        }
    }
}

/// Inbound message from the websocket task to the UI.
#[derive(Debug)]
pub enum Inbound {
    Connected,
    Disconnected,
    Reconnecting { attempt: u32, retry_in_ms: u64 },
    Event(ServerEvent),
}
