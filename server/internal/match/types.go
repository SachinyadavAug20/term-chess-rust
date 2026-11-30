package match

import "github.com/termchess/chess/server/internal/chess"

// Color is a side in a match.
type Color = chess.Color

// MatchID uniquely identifies a match.
type MatchID uint64

// UserID identifies a registered player.
type UserID string

// Chess color constants aliased for convenience.
const (
	White = chess.White
	Black = chess.Black
)

// Reason describes why a match ended.
type Reason int

const (
	ReasonNone Reason = iota
	ReasonResignation
	ReasonTimeout
	ReasonCheckmate
	ReasonStalemate
	ReasonDraw
)

// MatchStatus is the lifecycle state of a match.
type MatchStatus int

const (
	StatusInProgress MatchStatus = iota
	StatusCheckmate
	StatusStalemate
	StatusDraw
	StatusResigned
	StatusTimeout
)

// HistoryEntry records a single applied move.
type HistoryEntry struct {
	Ply     int
	SAN     string
	UCI     string
	MsSpent int64
}

// Event is emitted by a match for every state-changing action.
type Event struct {
	MsgID   string
	Type    EventType
	MatchID MatchID
	Winner  UserID
	Reason  Reason
	Status  MatchStatus
	FEN     string
}

// EventType categorizes a match event.
type EventType string

const (
	EventMoveApplied EventType = "move_applied"
	EventResigned    EventType = "resigned"
	EventTimeout     EventType = "timeout"
	EventDraw        EventType = "draw"
)

// Result records the outcome of a completed match for rating purposes.
type Result struct {
	Winner   UserID
	Reason   Reason
	WhiteElo int
	BlackElo int
}
