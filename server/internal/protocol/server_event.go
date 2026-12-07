package protocol

import "encoding/json"

// ServerEvent is the discriminated union of all server→client events.
type ServerEvent struct {
	V     int         `json:"v"`
	ID    *string     `json:"id,omitempty"`
	Type  string      `json:"type"`
	TS    *int64      `json:"ts,omitempty"`
	Payload json.RawMessage `json:"payload"`
}

// --- auth ---
type AuthOK struct {
	UserID      string `json:"user_id"`
	Username    string `json:"username"`
	Rating      int    `json:"rating"`
	GamesPlayed int    `json:"games_played"`
}

// --- queue ---
type QueueStatus struct {
	Position          int    `json:"position"`
	EstimatedWaitMS   int    `json:"estimated_wait_ms"`
	Tolerance         int    `json:"tolerance"`
}

// --- match ---
type MatchFound struct {
	MatchID   string `json:"match_id"`
	Opponent  OpponentInfo `json:"opponent"`
	Color     string   `json:"color"`
	Rated     bool     `json:"rated"`
}

type OpponentInfo struct {
	UserID    string `json:"user_id"`
	Username  string `json:"username"`
	Rating    int    `json:"rating"`
	GamesPlayed int   `json:"games_played"`
	IsBot     bool   `json:"is_bot,omitempty"`
	LegendID  string `json:"legend_id,omitempty"`
	StyleTag  string `json:"style_tag,omitempty"`
}

// --- board ---
type BoardStateSync struct {
	MatchID   string `json:"match_id"`
	FEN       string `json:"fen"`
	Turn      string `json:"turn"`
	Status    string `json:"status"`
	Clocks    Clocks `json:"clocks"`
	LegalMoves []string `json:"legal_moves"`
	LastMove  *string `json:"last_move,omitempty"`
	InCheck   bool   `json:"in_check"`
}

type Clocks struct {
	WhiteMS int `json:"white_ms"`
	BlackMS int `json:"black_ms"`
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
	MatchID      string             `json:"match_id"`
	Result       string             `json:"result"`
	Reason       string             `json:"reason"`
	FinalMove    *string            `json:"final_move,omitempty"`
	RatingDelta  *RatingDelta       `json:"rating_delta,omitempty"`
	FEN          string             `json:"fen"`
}

type RatingDelta struct {
	White int `json:"white"`
	Black int `json:"black"`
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

// Known server event types.
const (
	TypeAuthOK             = "auth_ok"
	TypeQueueStatus        = "queue_status"
	TypeMatchFound         = "match_found"
	TypeBoardStateSync     = "board_state_sync"
	TypeChatBroadcast      = "chat_broadcast"
	TypeGameOver           = "game_over"
	TypeError              = "error"
	TypeServerNotice       = "server_notice"
	TypeOpponentReconnected = "opponent_reconnected"
)

// ServerTypes returns the set of all known server event type strings.
func ServerTypes() []string {
	return []string{
		TypeAuthOK,
		TypeQueueStatus,
		TypeMatchFound,
		TypeBoardStateSync,
		TypeChatBroadcast,
		TypeGameOver,
		TypeError,
		TypeServerNotice,
		TypeOpponentReconnected,
	}
}

// ParseServerEvent decodes a ServerEvent and type-asserts the payload into v.
func ParseServerEvent(evt ServerEvent, v any) error {
	return json.Unmarshal(evt.Payload, v)
}
