package protocol

import (
	"encoding/json"
	"fmt"
)

// ErrorCode is a machine-readable error code.
type ErrorCode string

// ErrCode is an alias for ErrorCode, kept for compatibility with callers.
type ErrCode = ErrorCode

const (
	ErrUnsupportedVersion ErrorCode = "unsupported_version"
	ErrNotYourTurn        ErrorCode = "not_your_turn"
	ErrIllegalMove        ErrorCode = "illegal_move"
	ErrRateLimited        ErrorCode = "rate_limited"
	ErrUnauthorized       ErrorCode = "unauthorized"
	ErrBadRequest         ErrorCode = "bad_request"
	ErrRoomNotFound       ErrorCode = "room_not_found"
	ErrRoomFull           ErrorCode = "room_full"
	ErrRoomExpired        ErrorCode = "room_expired"
	ErrCannotJoinOwnRoom  ErrorCode = "cannot_join_own_room"
	ErrChatRateLimited    ErrorCode = "chat_rate_limited"
	ErrInternal           ErrorCode = "internal"
	ErrBadCredentials     ErrorCode = "bad_credentials"
	ErrMatchNotFound      ErrorCode = "match_not_found"
	ErrMatchOver          ErrorCode = "match_over"
)

// ProtocolError is a typed protocol error.
type ProtocolError struct {
	Code    ErrorCode `json:"code"`
	Message string    `json:"message"`
	MsgID   *string   `json:"msg_id,omitempty"`
}

func (e *ProtocolError) Error() string {
	return fmt.Sprintf("%s: %s", e.Code, e.Message)
}

// NewProtocolError creates a ProtocolError with the given code and message.
func NewProtocolError(code ErrorCode, message string) *ProtocolError {
	return &ProtocolError{Code: code, Message: message}
}

// WithMsgID attaches a client message id to the error.
func (e *ProtocolError) WithMsgID(id string) *ProtocolError {
	e.MsgID = &id
	return e
}

// Error is the wire representation of a protocol error.
type Error struct {
	V       int           `json:"v"`
	ID      *string       `json:"id,omitempty"`
	Type    string        `json:"type"`
	TS      *int64        `json:"ts,omitempty"`
	Payload ProtocolError `json:"payload"`
}

// NewError creates a server error event.
func NewError(msgID *string, code ErrorCode, message string) Error {
	return Error{
		V:       1,
		ID:      msgID,
		Type:    TypeError,
		Payload: ProtocolError{Code: code, Message: message, MsgID: msgID},
	}
}

// MarshalJSON implements custom JSON marshaling for Error.
func (e Error) MarshalJSON() ([]byte, error) {
	type alias Error
	return json.Marshal(alias(e))
}

// UnmarshalJSON implements custom JSON unmarshaling for Error.
func (e *Error) UnmarshalJSON(data []byte) error {
	type alias Error
	return json.Unmarshal(data, (*alias)(e))
}
