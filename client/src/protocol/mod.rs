use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Supported protocol major version.
pub const VERSION: i32 = 1;

/// The wire envelope shared by clients and servers.
///
/// Every frame is exactly: { "v": 1, "id": "...", "type": "...", "ts": ..., "payload": { } }
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Envelope {
    pub v: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ts: Option<i64>,
    pub payload: Value,
}

impl Envelope {
    pub fn decode(data: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(data)
    }

    pub fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }
}

/// Typed wire error returned to the peer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProtocolError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub msg_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fatal: Option<bool>,
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "protocol error: code={} message={}",
            self.code, self.message
        )
    }
}

impl std::error::Error for ProtocolError {}

impl ProtocolError {
    pub fn unsupported_version(msg_id: Option<String>) -> Self {
        Self {
            code: "unsupported_version".into(),
            message: "unsupported protocol version; expected v1".into(),
            msg_id,
            fatal: Some(true),
        }
    }

    pub fn bad_request(message: String, msg_id: Option<String>) -> Self {
        Self {
            code: "bad_request".into(),
            message,
            msg_id,
            fatal: Some(false),
        }
    }
}

// ---------------------------------------------------------------------------
// Shared types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimeControl {
    pub initial_ms: i32,
    pub increment_ms: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct User {
    pub user_id: String,
    pub username: String,
    pub rating: i32,
    pub games_played: i32,
    pub wins: i32,
    pub losses: i32,
    pub draws: i32,
    /// Additive v1 bot fields.
    #[serde(default)]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_bot: bool,
    #[serde(default)]
    #[serde(skip_serializing_if = "String::is_empty")]
    pub legend_id: String,
    #[serde(default)]
    #[serde(skip_serializing_if = "String::is_empty")]
    pub style_tag: String,
}

// ---------------------------------------------------------------------------
// Client messages
// ---------------------------------------------------------------------------

/// A decoded, type-dispatched client message. The `Unknown` variant is a
/// forward-compatibility catch-all carrying the raw payload `Value`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ClientMsg {
    Hello(Hello),
    Auth(Auth),
    QueueJoin(QueueJoin),
    CreateFriendRoom(CreateFriendRoom),
    JoinFriendRoom(JoinFriendRoom),
    MakeMove(MakeMove),
    SendChat(SendChat),
    Resign(Resign),
    QueueLeave(QueueLeave),
    ResumeMatch(ResumeMatch),
    RequestDraw(RequestDraw),
    AcceptDraw(AcceptDraw),
    DeclineDraw(DeclineDraw),
    Spectate(Spectate),
    CreateBotMatch(CreateBotMatch),
    Ping(Ping),
    Unknown { kind: String, payload: Value },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Auth {
    pub username: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub client: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueueJoin {
    pub time_control: TimeControl,
    pub mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rated: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Hello {
    pub handle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Welcome {
    pub user_id: String,
    pub handle: String,
    pub rating: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueueStatus {
    pub waiting_count: u32,
    pub elapsed_s: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoomError {
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CreateFriendRoom {
    pub time_control: TimeControl,
    pub color_pref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rated: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CreateBotMatch {
    pub legend_id: String,
    pub time_control: TimeControl,
    pub color_pref: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rated: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JoinFriendRoom {
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MakeMove {
    pub match_id: String,
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub promotion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SendChat {
    pub match_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Resign {
    pub match_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueueLeave;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResumeMatch {
    pub match_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RequestDraw {
    pub match_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AcceptDraw {
    pub match_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DeclineDraw {
    pub match_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Spectate {
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Ping;

impl ClientMsg {
    pub fn decode(envelope: &Envelope) -> Result<Self, ProtocolError> {
        if envelope.v != VERSION {
            return Err(ProtocolError::unsupported_version(envelope.id.clone()));
        }
        let payload = envelope.payload.clone();
        let msg = match envelope.kind.as_str() {
            "hello" => ClientMsg::Hello(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "auth" => ClientMsg::Auth(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "queue_join" => ClientMsg::QueueJoin(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "create_friend_room" => ClientMsg::CreateFriendRoom(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "create_bot_match" => ClientMsg::CreateBotMatch(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "join_friend_room" => ClientMsg::JoinFriendRoom(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "make_move" => ClientMsg::MakeMove(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "send_chat" => ClientMsg::SendChat(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "resign" => ClientMsg::Resign(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "queue_leave" => ClientMsg::QueueLeave(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "resume_match" => ClientMsg::ResumeMatch(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "request_draw" => ClientMsg::RequestDraw(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "accept_draw" => ClientMsg::AcceptDraw(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "decline_draw" => ClientMsg::DeclineDraw(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "spectate" => ClientMsg::Spectate(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "ping" => ClientMsg::Ping(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            kind => {
                return Ok(ClientMsg::Unknown {
                    kind: kind.to_string(),
                    payload,
                })
            }
        };
        Ok(msg)
    }
}

fn decode_payload<T: serde::de::DeserializeOwned>(
    payload: &Value,
    kind: &str,
    msg_id: Option<&str>,
) -> Result<T, ProtocolError> {
    serde_json::from_value(payload.clone()).map_err(|_| {
        ProtocolError::bad_request(
            format!("{kind} payload: invalid"),
            msg_id.map(|s| s.to_string()),
        )
    })
}

// ---------------------------------------------------------------------------
// Server events
// ---------------------------------------------------------------------------

/// A decoded, type-dispatched server event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ServerEvent {
    Welcome(Welcome),
    QueueStatus(QueueStatus),
    RoomError(RoomError),
    MatchFound(MatchFound),
    BoardStateSync(BoardStateSync),
    ChatBroadcast(ChatBroadcast),
    GameOver(GameOver),
    Error(ErrorEvent),
    FriendRoomCreated(FriendRoomCreated),
    FriendRoomJoined(FriendRoomJoined),
    MoveApplied(MoveApplied),
    OpponentDisconnected(OpponentDisconnected),
    OpponentReconnected(OpponentReconnected),
    DrawOffer(DrawOffer),
    ServerNotice(ServerNotice),
    Pong(Pong),
    AuthOk(AuthOk),
    Unknown { kind: String, payload: Value },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchFound {
    pub match_id: String,
    pub rated: bool,
    pub color: String,
    pub you: User,
    pub opponent: User,
    pub time_control: TimeControl,
    pub started_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BoardStateSync {
    pub match_id: String,
    pub fen: String,
    pub turn: String,
    pub status: String,
    pub ply: i32,
    pub check: bool,
    pub last_move: LastMove,
    pub legal_moves: Vec<String>,
    pub captured: std::collections::BTreeMap<String, Vec<String>>,
    pub history: Vec<HistoryMove>,
    pub players: Players,
    pub can_draw: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LastMove {
    pub from: String,
    pub to: String,
    pub san: String,
    pub uci: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Clocks {
    pub white_ms: i32,
    pub black_ms: i32,
    pub active: String,
    pub server_time_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HistoryMove {
    pub ply: i32,
    pub san: String,
    pub uci: String,
    pub ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Players {
    pub white: Player,
    pub black: Player,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Player {
    pub user_id: String,
    pub username: String,
    pub rating: i32,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatBroadcast {
    pub match_id: String,
    pub from: String,
    pub from_username: String,
    pub text: String,
    pub seq: i32,
    pub at: String,
    pub system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GameOver {
    pub match_id: String,
    pub result: String,
    pub reason: String,
    pub winner: String,
    pub rating_delta: std::collections::BTreeMap<String, i32>,
    pub new_ratings: std::collections::BTreeMap<String, i32>,
    pub final_fen: String,
    pub pgn: String,
    pub ended_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ErrorEvent {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub msg_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fatal: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FriendRoomCreated {
    pub code: String,
    pub expires_at: String,
    pub share_text: String,
    pub time_control: TimeControl,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FriendRoomJoined {
    pub code: String,
    pub opponent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MoveApplied {
    pub san: String,
    pub uci: String,
    pub ply: i32,
    pub clock_after: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OpponentDisconnected {
    pub grace_ms: i32,
    pub deadline: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OpponentReconnected {
    pub user_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DrawOffer {
    pub from: String,
    pub expires_in_ms: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ServerNotice {
    pub level: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pong {
    pub echo_ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AuthOk {
    pub user: User,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

impl ServerEvent {
    pub fn decode(envelope: &Envelope) -> Result<Self, ProtocolError> {
        if envelope.v != VERSION {
            return Err(ProtocolError::unsupported_version(envelope.id.clone()));
        }
        let payload = envelope.payload.clone();
        let ev = match envelope.kind.as_str() {
            "welcome" => ServerEvent::Welcome(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "queue_status" => ServerEvent::QueueStatus(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "room_error" => ServerEvent::RoomError(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "match_found" => ServerEvent::MatchFound(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "board_state_sync" => ServerEvent::BoardStateSync(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "chat_broadcast" => ServerEvent::ChatBroadcast(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "game_over" => ServerEvent::GameOver(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "error" => ServerEvent::Error(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "friend_room_created" => ServerEvent::FriendRoomCreated(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "friend_room_joined" => ServerEvent::FriendRoomJoined(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "move_applied" => ServerEvent::MoveApplied(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "opponent_disconnected" => ServerEvent::OpponentDisconnected(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "opponent_reconnected" => ServerEvent::OpponentReconnected(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "draw_offer" => ServerEvent::DrawOffer(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "server_notice" => ServerEvent::ServerNotice(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "pong" => ServerEvent::Pong(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            "auth_ok" => ServerEvent::AuthOk(decode_payload(
                &payload,
                &envelope.kind,
                envelope.id.as_deref(),
            )?),
            kind => {
                return Ok(ServerEvent::Unknown {
                    kind: kind.to_string(),
                    payload,
                })
            }
        };
        Ok(ev)
    }

    pub fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_version_is_v1() {
        assert_eq!(VERSION, 1);
    }

    #[test]
    fn unknown_client_kind_catches_all() {
        let env = Envelope {
            v: 1,
            id: Some("c-1".into()),
            kind: "not_a_message".into(),
            ts: None,
            payload: serde_json::json!({}),
        };
        match ClientMsg::decode(&env) {
            Ok(ClientMsg::Unknown { kind, .. }) if kind == "not_a_message" => {}
            other => panic!("expected Unknown, got {other:?}"),
        }
    }

    #[test]
    fn v2_is_unsupported_version() {
        let env = Envelope {
            v: 2,
            id: Some("c-1".into()),
            kind: "auth".into(),
            ts: None,
            payload: serde_json::json!({}),
        };
        let err = ClientMsg::decode(&env).unwrap_err();
        assert_eq!(err.code, "unsupported_version");
        assert!(err.fatal.unwrap_or(false));
    }
}
