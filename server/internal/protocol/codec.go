package protocol

import (
	"encoding/json"
	"fmt"
)

// Codec encodes and decodes protocol envelopes.
type Codec struct{}

// NewCodec creates a new Codec.
func NewCodec() *Codec {
	return &Codec{}
}

// EncodeClientMsg marshals a ClientMsg to JSON bytes.
func (c *Codec) EncodeClientMsg(msg ClientMsg) ([]byte, error) {
	return json.Marshal(msg)
}

// DecodeClientMsg unmarshals JSON bytes into a ClientMsg.
func (c *Codec) DecodeClientMsg(data []byte) (ClientMsg, error) {
	var msg ClientMsg
	if err := json.Unmarshal(data, &msg); err != nil {
		return ClientMsg{}, fmt.Errorf("decode client msg: %w", err)
	}
	return msg, nil
}

// EncodeServerEvent marshals a ServerEvent to JSON bytes.
func (c *Codec) EncodeServerEvent(evt ServerEvent) ([]byte, error) {
	return json.Marshal(evt)
}

// DecodeServerEvent unmarshals JSON bytes into a ServerEvent.
func (c *Codec) DecodeServerEvent(data []byte) (ServerEvent, error) {
	var evt ServerEvent
	if err := json.Unmarshal(data, &evt); err != nil {
		return ServerEvent{}, fmt.Errorf("decode server event: %w", err)
	}
	return evt, nil
}

// Dispatch routes a decoded ClientMsg to the appropriate handler based on type.
// Unknown types return an error.
func (c *Codec) Dispatch(msg ClientMsg) (string, error) {
	switch msg.Type {
	case TypeHello, TypeAuth, TypeQueueJoin, TypeQueueLeave,
		TypeCreateFriendRoom, TypeJoinFriendRoom,
		TypeMakeMove, TypeSendChat, TypeResign,
		TypeResumeMatch, TypeRequestDraw, TypeAcceptDraw,
		TypeDeclineDraw, TypeCreateBotMatch, TypePing,
		TypeDrawOffer:
		return msg.Type, nil
	default:
		return "", &ProtocolError{
			Code:    ErrBadRequest,
			Message: fmt.Sprintf("unknown message type: %q", msg.Type),
		}
	}
}
