package protocol

import (
	"encoding/json"
	"fmt"
)

// ServerEvent is a decoded, type-dispatched server event.
type ServerEvent struct {
	Envelope Envelope
	Payload  interface{}
}

// Server event payloads (wire field names are snake_case).

type MatchFound struct {
	MatchID     string      `json:"match_id"`
	Rated       bool        `json:"rated"`
	Color       string      `json:"color"`
	You         User        `json:"you"`
	Opponent    User        `json:"opponent"`
	TimeControl TimeControl `json:"time_control"`
	StartedAt   string      `json:"started_at"`
}

type BoardStateSync struct {
	MatchID    string              `json:"match_id"`
	Fen        string              `json:"fen"`
	Turn       string              `json:"turn"`
	Status     string              `json:"status"`
	Ply        int                 `json:"ply"`
	Check      bool                `json:"check"`
	LastMove   LastMove            `json:"last_move"`
	LegalMoves []string            `json:"legal_moves"`
	Clocks     Clocks              `json:"clocks"`
	Captured   map[string][]string `json:"captured"`
	History    []HistoryMove       `json:"history"`
	Players    Players             `json:"players"`
	CanDraw    bool                `json:"can_draw"`
}

type LastMove struct {
	From string `json:"from"`
	To   string `json:"to"`
	San  string `json:"san"`
	Uci  string `json:"uci"`
}

type Clocks struct {
	WhiteMS      int    `json:"white_ms"`
	BlackMS      int    `json:"black_ms"`
	Active       string `json:"active"`
	ServerTimeMS int64  `json:"server_time_ms"`
}

type HistoryMove struct {
	Ply int    `json:"ply"`
	San string `json:"san"`
	Uci string `json:"uci"`
	MS  int64  `json:"ms"`
}

type Players struct {
	White Player `json:"white"`
	Black Player `json:"black"`
}

type Player struct {
	UserID    string `json:"user_id"`
	Username  string `json:"username"`
	Rating    int    `json:"rating"`
	Connected bool   `json:"connected"`
}

type ChatBroadcast struct {
	MatchID      string `json:"match_id"`
	From         string `json:"from"`
	FromUsername string `json:"from_username"`
	Text         string `json:"text"`
	Seq          int    `json:"seq"`
	At           string `json:"at"`
	System       bool   `json:"system"`
}

type GameOver struct {
	MatchID     string         `json:"match_id"`
	Result      string         `json:"result"`
	Reason      string         `json:"reason"`
	Winner      string         `json:"winner"`
	RatingDelta map[string]int `json:"rating_delta"`
	NewRatings  map[string]int `json:"new_ratings"`
	FinalFen    string         `json:"final_fen"`
	Pgn         string         `json:"pgn"`
	EndedAt     string         `json:"ended_at"`
}

type ErrorEvent struct {
	Code    string `json:"code"`
	Message string `json:"message"`
	MsgID   string `json:"msg_id,omitempty"`
	Fatal   bool   `json:"fatal,omitempty"`
}

type FriendRoomCreated struct {
	Code        string      `json:"code"`
	ExpiresAt   string      `json:"expires_at"`
	ShareText   string      `json:"share_text"`
	TimeControl TimeControl `json:"time_control"`
}

type FriendRoomJoined struct {
	Code     string `json:"code"`
	Opponent string `json:"opponent"`
}

type MoveApplied struct {
	San        string `json:"san"`
	Uci        string `json:"uci"`
	Ply        int    `json:"ply"`
	ClockAfter int    `json:"clock_after"`
}

type OpponentDisconnected struct {
	GraceMS  int    `json:"grace_ms"`
	Deadline string `json:"deadline"`
}

type OpponentReconnected struct {
	UserID string `json:"user_id"`
}

type DrawOffer struct {
	From        string `json:"from"`
	ExpiresInMS int    `json:"expires_in_ms"`
}

type ServerNotice struct {
	Level string `json:"level"`
	Text  string `json:"text"`
}

type Pong struct {
	EchoTS int64 `json:"echo_ts"`
}

type AuthOk struct {
	User  User   `json:"user"`
	Token string `json:"token,omitempty"`
}

// DecodeServerEvent parses a server frame, validates the protocol version, dispatches on
// the type discriminator, and decodes the payload into the matching Go struct.
func DecodeServerEvent(data []byte) (*ServerEvent, error) {
	env, err := DecodeEnvelope(data)
	if err != nil {
		return nil, err
	}
	if err := ValidateVersion(env); err != nil {
		return nil, err
	}
	ev := &ServerEvent{Envelope: env}
	switch env.Type {
	case "auth_ok":
		var p AuthOk
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("auth_ok payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "match_found":
		var p MatchFound
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("match_found payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "board_state_sync":
		var p BoardStateSync
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("board_state_sync payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "chat_broadcast":
		var p ChatBroadcast
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("chat_broadcast payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "game_over":
		var p GameOver
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("game_over payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "error":
		var p ErrorEvent
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("error payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "friend_room_created":
		var p FriendRoomCreated
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("friend_room_created payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "friend_room_joined":
		var p FriendRoomJoined
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("friend_room_joined payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "move_applied":
		var p MoveApplied
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("move_applied payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "opponent_disconnected":
		var p OpponentDisconnected
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("opponent_disconnected payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "opponent_reconnected":
		var p OpponentReconnected
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("opponent_reconnected payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "draw_offer":
		var p DrawOffer
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("draw_offer payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "server_notice":
		var p ServerNotice
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("server_notice payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	case "pong":
		var p Pong
		if err := json.Unmarshal(env.Payload, &p); err != nil {
			return nil, &ProtocolError{Code: ErrBadRequest, Message: fmt.Sprintf("pong payload: %s", err), MsgID: env.ID}
		}
		ev.Payload = p
	default:
		return nil, UnknownType(env.Type, env.ID)
	}
	return ev, nil
}

// EncodeServerEvent re-marshals the server event back to wire bytes for byte-stable
// round-trips. The payload is re-encoded from the decoded struct.
func EncodeServerEvent(ev ServerEvent) ([]byte, error) {
	payload, err := json.Marshal(ev.Payload)
	if err != nil {
		return nil, err
	}
	out := Envelope{
		V:       ev.Envelope.V,
		ID:      ev.Envelope.ID,
		Type:    ev.Envelope.Type,
		TS:      ev.Envelope.TS,
		Payload: payload,
	}
	return out.Encode()
}
