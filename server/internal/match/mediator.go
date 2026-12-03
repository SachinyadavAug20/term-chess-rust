package match

import (
	"github.com/termchess/chess/server/internal/protocol"
)

// ChatMediator is the mediator side of the chat mediator pattern: it relays
// chat between colleagues without them knowing each other.
type ChatMediator interface {
	SendMessage(from UserID, text string)
	AddUser(user UserID)
	RemoveUser(user UserID)
}

// Colleague is a participant in a mediated chat.
type Colleague interface {
	ReceiveMessage(from UserID, text string)
	ReceiveBoardState(bs protocol.BoardStateSync)
}

// Match implements Colleague so it can receive in-match chat and forward it
// through an injected emit sink.
type EmitFunc func(event Event)
