// Package store persists users, sessions, matches, moves, and ratings.
package store

import (
	"errors"
	"time"
)

// Err variants returned by the store.
var (
	ErrUserExists     = errors.New("user already exists")
	ErrUserNotFound   = errors.New("user not found")
	ErrBadCredentials = errors.New("bad credentials")
	ErrSessionInvalid = errors.New("invalid session")
	ErrSessionRevoked = errors.New("session revoked")
	ErrSessionExpired = errors.New("session expired")
)

// GameResult is the outcome of a completed match, persisted atomically.
type GameResult struct {
	MatchID  string
	WhiteID  string
	BlackID  string
	WinnerID string
	Reason   string
	WhiteElo int
	BlackElo int
	Moves    []Move
}

// Move records a single played move.
type Move struct {
	MatchID string
	Ply     int
	UCI     string
	SAN     string
	MsSpent int64
}

// Game is a compact match summary for recent-game queries.
type Game struct {
	ID       string
	WhiteID  string
	BlackID  string
	WinnerID string
	Reason   string
	EndedAt  time.Time
}

// Store is the persistence interface. Implementations must be safe for
// concurrent use.
type Store interface {
	// CreateOrGetUser returns the id for username, creating it on first sight.
	CreateOrGetUser(username string) (userID string, created bool, err error)
	// GetRating returns the user's current rating.
	GetRating(userID string) (int, error)
	// SetPassword stores an Argon2id hash for the user.
	SetPassword(userID, password string) error
	// CheckPassword verifies the password. Unknown users and bad passwords are
	// indistinguishable: both return (false, nil).
	CheckPassword(userID, password string) (bool, error)
	// CreateSession mints an HMAC session token valid for 30 days.
	CreateSession(userID string) (token string, expiresAt time.Time, err error)
	// ValidateSession returns the user id for a valid, unrevoked, unexpired token.
	ValidateSession(token string) (userID string, err error)
	// RevokeSession invalidates a token.
	RevokeSession(token string) error
	// RecordResult writes match, moves, rating history, and counters in one
	// atomic transaction.
	RecordResult(result GameResult) error
	// RecentGames returns the n most recent games for user, ended_at DESC.
	RecentGames(userID string, n int) ([]Game, error)
	Close() error
}

// CounterDelta describes how a single user's counters change.
type CounterDelta struct {
	GamesPlayed int
	Wins        int
	Losses      int
	Draws       int
}

// ResultOutcome maps a match reason to the per-user counter deltas.
func ResultOutcome(reason, winnerID, whiteID, blackID string) (white, black CounterDelta) {
	white.GamesPlayed = 1
	black.GamesPlayed = 1
	switch reason {
	case "resignation", "checkmate", "timeout":
		if winnerID == whiteID {
			white.Wins = 1
			black.Losses = 1
		} else {
			black.Wins = 1
			white.Losses = 1
		}
	case "draw", "stalemate", "abandonment":
		white.Draws = 1
		black.Draws = 1
	}
	return white, black
}
