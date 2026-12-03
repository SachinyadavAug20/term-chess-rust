package protocol

import (
	"encoding/json"
	"fmt"
)

// Shared types referenced by both client and server payloads.

type TimeControl struct {
	InitialMS   int `json:"initial_ms"`
	IncrementMS int `json:"increment_ms"`
}

type User struct {
	UserID      string `json:"user_id"`
	Username    string `json:"username"`
	Rating      int    `json:"rating"`
	GamesPlayed int    `json:"games_played"`
	Wins        int    `json:"wins"`
	Losses      int    `json:"losses"`
	Draws       int    `json:"draws"`
	// Additive v1 bot fields.
	IsBot    bool   `json:"is_bot,omitempty"`
	LegendID string `json:"legend_id,omitempty"`
	StyleTag string `json:"style_tag,omitempty"`
}

// ClientMsg is a decoded, type-dispatched client message.
type ClientMsg struct {
	Envelope Envelope
	Payload  interface{}
}

// Client request payloads (wire field names are snake_case).

type Auth struct {
	Username string  `json:"username"`
	Password *string `json:"password,omitempty"`
	Token    *string `json:"token,omitempty"`
	Client   string  `json:"client"`
}

type QueueJoin struct {
	TimeControl      TimeControl `json:"time_control"`
	Rated            *bool       `json:"rated,omitempty"`
	AllowBotFallback *bool       `json:"allow_bot_fallback,omitempty"`
}

type CreateFriendRoom struct {
	TimeControl TimeControl `json:"time_control"`
	ColorPref   string      `json:"color_pref"`
	Rated       *bool       `json:"rated,omitempty"`
}

type CreateBotMatch struct {
	LegendID    string      `json:"legend_id"`
	TimeControl TimeControl `json:"time_control"`
	ColorPref   string      `json:"color_pref"`
	Rated       *bool       `json:"rated,omitempty"`
}

type JoinFriendRoom struct {
	Code string `json:"code"`
}

type MakeMove struct {
	MatchID   string  `json:"match_id"`
	From      string  `json:"from"`
	To        string  `json:"to"`
	Promotion *string `json:"promotion,omitempty"`
}

type SendChat struct {
	MatchID string `json:"match_id"`
	Text    string `json:"text"`
}

type Resign struct {
	MatchID string `json:"match_id"`
}

type QueueLeave struct{}

type ResumeMatch struct {
	MatchID string `json:"match_id"`
}

type RequestDraw struct {
	MatchID string `json:"match_id"`
}

type AcceptDraw struct {
	MatchID string `json:"match_id"`
}

type DeclineDraw struct {
	MatchID string `json:"match_id"`
}

type Spectate struct {
	Code string `json:"code"`
}

type Ping struct{}

// DecodeClientMsg parses a client frame, validates the protocol version, dispatches on
// the type discriminator, and decodes the payload into the matching Go struct. An
// unknown type yields a typed ProtocolError; an unsupported version yields
// unsupported_version.
func DecodeClientMsg(data []byte) (*ClientMsg, error) {
	env, err := DecodeEnvelope(data)
	if err != nil {
		return nil, err
	}
	if err := ValidateVersion(env); err != nil {
		return nil, err
	}
	msg := &ClientMsg{Envelope: env}
	switch env.Type {
	case "auth":
		var p Auth
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("auth payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "queue_join":
		var p QueueJoin
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("queue_join payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "create_friend_room":
		var p CreateFriendRoom
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("create_friend_room payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "create_bot_match":
		var p CreateBotMatch
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("create_bot_match payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "join_friend_room":
		var p JoinFriendRoom
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("join_friend_room payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "make_move":
		var p MakeMove
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("make_move payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "send_chat":
		var p SendChat
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("send_chat payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "resign":
		var p Resign
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("resign payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "queue_leave":
		msg.Payload = QueueLeave{}
	case "resume_match":
		var p ResumeMatch
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("resume_match payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "request_draw":
		var p RequestDraw
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("request_draw payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "accept_draw":
		var p AcceptDraw
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("accept_draw payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "decline_draw":
		var p DeclineDraw
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("decline_draw payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "spectate":
		var p Spectate
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("spectate payload: %s", err), MsgID: env.ID}
		}
		msg.Payload = p
	case "ping":
		msg.Payload = Ping{}
	default:
		return nil, UnknownType(env.Type, env.ID)
	}
	return msg, nil
}
