package protocol

import "fmt"

// ErrCode is a machine-readable wire error code.
type ErrCode string

const (
	ErrUnsupportedVersion ErrCode = "unsupported_version"
	ErrBadRequest         ErrCode = "bad_request"
	ErrUnauthorized       ErrCode = "unauthorized"
	ErrUsernameTaken      ErrCode = "username_taken"
	ErrBadCredentials     ErrCode = "bad_credentials"
	ErrRateLimited        ErrCode = "rate_limited"
	ErrNotInQueue         ErrCode = "not_in_queue"
	ErrAlreadyQueued      ErrCode = "already_queued"
	ErrRoomNotFound       ErrCode = "room_not_found"
	ErrRoomFull           ErrCode = "room_full"
	ErrRoomExpired        ErrCode = "room_expired"
	ErrMatchNotFound      ErrCode = "match_not_found"
	ErrMatchOver          ErrCode = "match_over"
	ErrNotYourTurn        ErrCode = "not_your_turn"
	ErrIllegalMove        ErrCode = "illegal_move"
	ErrClockExpired       ErrCode = "clock_expired"
	ErrChatTooLong        ErrCode = "chat_too_long"
	ErrChatRateLimited    ErrCode = "chat_rate_limited"
	ErrInternal           ErrCode = "internal"
)

// ProtocolError is a typed error returned to the peer over the wire.
type ProtocolError struct {
	Code    ErrCode `json:"code"`
	Message string  `json:"message"`
	MsgID   string  `json:"msg_id,omitempty"`
	Fatal   bool    `json:"fatal,omitempty"`
}

func (e *ProtocolError) Error() string {
	return fmt.Sprintf("protocol error: code=%s message=%s", e.Code, e.Message)
}

// UnsupportedVersion reports that the frame's protocol major version is not v1.
func UnsupportedVersionError(msgID string) *ProtocolError {
	return &ProtocolError{
		Code:    ErrUnsupportedVersion,
		Message: "unsupported protocol version; expected v1",
		MsgID:   msgID,
		Fatal:   true,
	}
}

// UnknownType reports that the frame's type discriminator is not recognised.
func UnknownType(typeName, msgID string) *ProtocolError {
	return &ProtocolError{
		Code:    ErrBadRequest,
		Message: fmt.Sprintf("unknown message type %q", typeName),
		MsgID:   msgID,
		Fatal:   false,
	}
}

// IsProtocolError reports whether err is a *ProtocolError.
func IsProtocolError(err error) bool {
	_, ok := err.(*ProtocolError)
	return ok
}
