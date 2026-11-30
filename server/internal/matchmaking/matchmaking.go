// Package matchmaking defines pluggable matchmaking strategies used by the
// GameManager to pair queued tickets into matches.
package matchmaking

import "time"

// TimeControl describes a time control (initial + increment in milliseconds).
type TimeControl struct {
	InitialMS   int
	IncrementMS int
}

// Ticket is a player waiting in a queue.
type Ticket struct {
	UserID      string
	Rating      int
	Rated       bool
	TimeControl TimeControl
	RoomCode    string // non-empty for friend-room tickets
	EnqueuedAt  time.Time
}

// MatchingStrategy picks a pair of tickets from a pool. The implementation
// must be pure: it must not mutate the input pool.
type MatchingStrategy interface {
	FindMatch(pool []Ticket) (a, b *Ticket, ok bool)
}

// StubStrategy pairs the first two tickets in the pool (FIFO). Used by the
// GameManager tests in TICKET-09.
type StubStrategy struct{}

// FindMatch implements MatchingStrategy for tests.
func (StubStrategy) FindMatch(pool []Ticket) (*Ticket, *Ticket, bool) {
	if len(pool) < 2 {
		return nil, nil, false
	}
	return &pool[0], &pool[1], true
}
