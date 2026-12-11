package protocol

import "encoding/json"

// ClientMsg is the discriminated union of all client→server messages.
// The `type` field selects the variant; unknown types are caught by
// decoder.Dispatch.
type ClientMsg struct {
	Envelope
	Payload json.RawMessage `json:"payload"`
}

// Envelope is the wire envelope shared by clients and servers.
type Envelope struct {
	V    int     `json:"v"`
	ID   *string `json:"id,omitempty"`
	Type string  `json:"type"`
	TS   *int64  `json:"ts,omitempty"`
}

// --- handshake ---
type Hello struct {
	Handle        string `json:"handle"`
	ClientVersion string `json:"client_version,omitempty"`
}

// --- auth ---
type Auth struct {
	Username string `json:"username"`
	Password string `json:"password,omitempty"`
	Token    string `json:"token,omitempty"`
	Client   string `json:"client,omitempty"`
}

// --- shared ---
type TimeControl struct {
	InitialMS   int `json:"initial_ms"`
	IncrementMS int `json:"increment_ms"`
}

// --- queue ---
type QueueJoin struct {
	TimeControl      TimeControl `json:"time_control"`
	Mode             string      `json:"mode"`
	Rated            *bool       `json:"rated,omitempty"`
	AllowBotFallback *bool       `json:"allow_bot_fallback,omitempty"`
}
type QueueLeave struct{}

// --- friend rooms ---
type CreateFriendRoom struct {
	TimeControl TimeControl `json:"time_control"`
	ColorPref   string      `json:"color_pref,omitempty"`
	Rated       *bool       `json:"rated,omitempty"`
}
type JoinFriendRoom struct {
	Code string `json:"code"`
}

// --- moves ---
type MakeMove struct {
	MatchID   string `json:"match_id"`
	From      string `json:"from"`
	To        string `json:"to"`
	Promotion string `json:"promotion,omitempty"`
}

// --- chat ---
type SendChat struct {
	MatchID string `json:"match_id"`
	Text    string `json:"text"`
}

// --- resignation ---
type Resign struct {
	MatchID string `json:"match_id"`
}

// --- resume ---
type ResumeMatch struct {
	MatchID string `json:"match_id"`
}

// --- draw ---
type RequestDraw struct {
	MatchID string `json:"match_id"`
}
type AcceptDraw struct {
	MatchID string `json:"match_id"`
	Accept  bool   `json:"accept"`
}
type DeclineDraw struct {
	MatchID string `json:"match_id"`
}

// --- bot ---
type CreateBotMatch struct {
	LegendID    string      `json:"legend_id"`
	TimeControl TimeControl `json:"time_control"`
	ColorPref   string      `json:"color_pref,omitempty"`
	Rated       *bool       `json:"rated,omitempty"`
}

// --- ping ---
type Ping struct {
	Payload string `json:"payload,omitempty"`
}

// --- draw offer ---
type DrawOffer struct {
	MatchID string `json:"match_id"`
}

// Known client message types.
const (
	TypeHello            = "hello"
	TypeAuth             = "auth"
	TypeQueueJoin        = "queue_join"
	TypeQueueLeave       = "queue_leave"
	TypeCreateFriendRoom = "create_friend_room"
	TypeJoinFriendRoom   = "join_friend_room"
	TypeMakeMove         = "make_move"
	TypeSendChat         = "send_chat"
	TypeResign           = "resign"
	TypeResumeMatch      = "resume_match"
	TypeRequestDraw      = "request_draw"
	TypeAcceptDraw       = "accept_draw"
	TypeDeclineDraw      = "decline_draw"
	TypeCreateBotMatch   = "create_bot_match"
	TypePing             = "ping"
	TypeDrawOffer        = "draw_offer"
)

// ClientTypes returns the set of all known client message type strings.
func ClientTypes() []string {
	return []string{
		TypeHello,
		TypeAuth,
		TypeQueueJoin,
		TypeQueueLeave,
		TypeCreateFriendRoom,
		TypeJoinFriendRoom,
		TypeMakeMove,
		TypeSendChat,
		TypeResign,
		TypeResumeMatch,
		TypeRequestDraw,
		TypeAcceptDraw,
		TypeDeclineDraw,
		TypeCreateBotMatch,
		TypePing,
		TypeDrawOffer,
	}
}

// ParseClientMsg decodes a ClientMsg and type-asserts the payload into v.
func ParseClientMsg(msg ClientMsg, v any) error {
	return json.Unmarshal(msg.Payload, v)
}

// Encode marshals the ClientMsg to JSON bytes.
func (m ClientMsg) Encode() ([]byte, error) {
	return json.Marshal(m)
}

// DecodeClientMsg decodes raw JSON bytes into a ClientMsg envelope.
func DecodeClientMsg(data []byte) (*ClientMsg, error) {
	var msg ClientMsg
	if err := json.Unmarshal(data, &msg); err != nil {
		return nil, err
	}
	return &msg, nil
}
