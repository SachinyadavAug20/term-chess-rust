package protocol

import "encoding/json"

// ServerEvent is the discriminated union of all server→client events.
type ServerEvent struct {
	V       int             `json:"v"`
	ID      *string         `json:"id,omitempty"`
	Type    string          `json:"type"`
	TS      *int64          `json:"ts,omitempty"`
	Payload json.RawMessage `json:"payload"`
}

// ErrorEvent is the wire representation of a protocol error.
type ErrorEvent struct {
	Code    string `json:"code"`
	Message string `json:"message"`
	MsgID   string `json:"msg_id,omitempty"`
}

// --- handshake ---
type Welcome struct {
	UserID string `json:"user_id"`
	Handle string `json:"handle"`
	Rating int    `json:"rating"`
}

// --- auth ---
type AuthOK struct {
	UserID      string `json:"user_id"`
	Username    string `json:"username"`
	Rating      int    `json:"rating"`
	GamesPlayed int    `json:"games_played"`
}

// AuthOk (capital Ok) is used by the WebSocket session for auth responses.
type AuthOk struct {
	User  User   `json:"user"`
	Token string `json:"token,omitempty"`
}

// User is an authenticated user.
type User struct {
	UserID      string `json:"user_id"`
	Username    string `json:"username"`
	Rating      int    `json:"rating"`
	GamesPlayed int    `json:"games_played"`
	IsBot       bool   `json:"is_bot,omitempty"`
	LegendID    string `json:"legend_id,omitempty"`
	StyleTag    string `json:"style_tag,omitempty"`
}

// --- queue ---
type QueueStatus struct {
	WaitingCount int `json:"waiting_count"`
	ElapsedS     int `json:"elapsed_s"`
}

// --- match ---
type MatchFound struct {
	MatchID     string      `json:"match_id"`
	Color       string      `json:"color"`
	You         User        `json:"you"`
	Opponent    User        `json:"opponent"`
	TimeControl TimeControl `json:"time_control"`
	FEN         string      `json:"fen"`
	WhiteMS     int         `json:"white_ms"`
	BlackMS     int         `json:"black_ms"`
	Rated       bool        `json:"rated"`
	StartedAt   string      `json:"started_at"`
}

type OpponentInfo struct {
	UserID      string `json:"user_id"`
	Username    string `json:"username"`
	Rating      int    `json:"rating"`
	GamesPlayed int    `json:"games_played"`
	IsBot       bool   `json:"is_bot,omitempty"`
	LegendID    string `json:"legend_id,omitempty"`
	StyleTag    string `json:"style_tag,omitempty"`
}

// --- friend rooms ---
type RoomCreated struct {
	Code        string      `json:"code"`
	ExpiresAt   string      `json:"expires_at"`
	ShareText   string      `json:"share_text"`
	TimeControl TimeControl `json:"time_control"`
}

type RoomJoined struct {
	Code     string `json:"code"`
	Opponent string `json:"opponent"`
}

type RoomError struct {
	Reason string `json:"reason"`
}

type OpponentDisconnected struct {
	MatchID string `json:"match_id"`
	GraceS  int    `json:"grace_s"`
}

// --- board ---
type LastMove struct {
	From string `json:"from"`
	To   string `json:"to"`
	San  string `json:"san"`
	Uci  string `json:"uci"`
}

type Player struct {
	UserID    string `json:"user_id"`
	Rating    int    `json:"rating"`
	Connected bool   `json:"connected"`
}

type Players struct {
	White Player `json:"white"`
	Black Player `json:"black"`
}

type BoardStateSync struct {
	MatchID    string   `json:"match_id"`
	Fen        string   `json:"fen"`
	Turn       string   `json:"turn"`
	WhiteMS    int      `json:"white_ms"`
	BlackMS    int      `json:"black_ms"`
	Status     string   `json:"status"`
	Ply        int      `json:"ply"`
	Check      bool     `json:"is_check"`
	LastMove   LastMove `json:"last_move"`
	LegalMoves []string `json:"legal_moves"`
	Players    Players  `json:"players"`
}

// --- chat ---
type ChatBroadcast struct {
	MatchID  string `json:"match_id"`
	UserID   string `json:"user_id"`
	Username string `json:"username"`
	Text     string `json:"text"`
	Seq      int    `json:"seq"`
	TS       int64  `json:"ts"`
}

// --- game over ---
type GameOver struct {
	MatchID     string       `json:"match_id"`
	Result      string       `json:"result"`
	Reason      string       `json:"reason"`
	WinnerID    string       `json:"winner_id"`
	WhiteRating int          `json:"white_rating"`
	BlackRating int          `json:"black_rating"`
	WhiteDelta  int          `json:"white_delta"`
	BlackDelta  int          `json:"black_delta"`
	RatingDelta *RatingDelta `json:"rating_delta,omitempty"`
	FinalMove   *string      `json:"final_move,omitempty"`
	FEN         string       `json:"fen"`
}

type RatingDelta struct {
	White int `json:"white"`
	Black int `json:"black"`
}

// --- draw ---
type DrawOffered struct {
	MatchID    string `json:"match_id"`
	FromHandle string `json:"from_handle"`
}

// --- server notice ---
type ServerNotice struct {
	Code    string `json:"code"`
	Message string `json:"message"`
	TS      int64  `json:"ts"`
}

// --- opponent reconnected ---
type OpponentReconnected struct {
	MatchID  string `json:"match_id"`
	UserID   string `json:"user_id"`
	Username string `json:"username"`
	GraceMS  int    `json:"grace_ms"`
}

// Pong is a heartbeat response.
type Pong struct{}

// Known server event types.
const (
	TypeWelcome             = "welcome"
	TypeAuthOK              = "auth_ok"
	TypeQueueStatus         = "queue_status"
	TypeMatchFound          = "match_found"
	TypeBoardStateSync      = "board_state_sync"
	TypeChatBroadcast       = "chat_broadcast"
	TypeGameOver            = "game_over"
	TypeError               = "error"
	TypeServerNotice        = "server_notice"
	TypeOpponentReconnected = "opponent_reconnected"
	TypePong                = "pong"
	TypeFriendRoomCreated   = "friend_room_created"
	TypeFriendRoomJoined    = "friend_room_joined"
)

// ServerTypes returns the set of all known server event type strings.
func ServerTypes() []string {
	return []string{
		TypeWelcome,
		TypeAuthOK,
		TypeQueueStatus,
		TypeMatchFound,
		TypeBoardStateSync,
		TypeChatBroadcast,
		TypeGameOver,
		TypeError,
		TypeServerNotice,
		TypeOpponentReconnected,
		TypePong,
		TypeFriendRoomCreated,
		TypeFriendRoomJoined,
	}
}

// ParseServerEvent decodes a ServerEvent and type-asserts the payload into v.
func ParseServerEvent(evt ServerEvent, v any) error {
	return json.Unmarshal(evt.Payload, v)
}

// DecodeServerEvent decodes raw JSON bytes into a ServerEvent.
func DecodeServerEvent(data []byte) (*ServerEvent, error) {
	var evt ServerEvent
	if err := json.Unmarshal(data, &evt); err != nil {
		return nil, err
	}
	return &evt, nil
}
