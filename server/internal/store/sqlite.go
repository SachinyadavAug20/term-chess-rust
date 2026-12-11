package store

import (
	"crypto/rand"
	"database/sql"
	"encoding/hex"
	"fmt"
	"sync"
	"time"

	_ "modernc.org/sqlite"
)

// SQLiteStore is the modernc.org/sqlite implementation of Store.
type SQLiteStore struct {
	db     *sql.DB
	secret []byte
	mu     sync.Mutex // guards injectFailAt / injectFailCount
	// injectFailAt forces the Nth internal operation of RecordResult to fail,
	// exercising rollback. 0 = disabled. Test-only.
	injectFailAt    int
	injectFailCount int
}

// Open creates (or opens) the SQLite database at path, applies WAL settings,
// runs migrations, and returns a Store.
func Open(path, authSecret string) (*SQLiteStore, error) {
	db, err := sql.Open("sqlite", path+"?_busy_timeout=5000&_journal_mode=WAL")
	if err != nil {
		return nil, fmt.Errorf("open sqlite: %w", err)
	}
	if err := openSchema(db); err != nil {
		db.Close()
		return nil, err
	}
	return &SQLiteStore{db: db, secret: []byte(authSecret)}, nil
}

// New wraps an existing *sql.DB (useful for tests with an in-memory DB).
func New(db *sql.DB, authSecret string) *SQLiteStore {
	return &SQLiteStore{db: db, secret: []byte(authSecret)}
}

// Close releases the database connection.
func (s *SQLiteStore) Close() error { return s.db.Close() }

// failNext injects a failure at the Nth RecordResult operation (test only).
func (s *SQLiteStore) failNext(n int) {
	s.mu.Lock()
	s.injectFailAt = n
	s.injectFailCount = 0
	s.mu.Unlock()
}

// CreateOrGetUser returns the id for username, creating it on first sight.
// Race-safe: a unique index on username plus a retry loop handles concurrent
// creators (exactly one wins the insert).
func (s *SQLiteStore) CreateOrGetUser(username string) (string, bool, error) {
	if username == "" {
		return "", false, ErrUserNotFound
	}
	// Fast path: existing user.
	var id string
	if err := s.db.QueryRow(`SELECT id FROM users WHERE username = ?`, username).Scan(&id); err == nil {
		return id, false, nil
	} else if err != sql.ErrNoRows {
		return "", false, err
	}
	// Insert; the unique index guarantees a single winner under concurrency.
	id = newID()
	_, err := s.db.Exec(`INSERT INTO users(id, username, password_hash, rating) VALUES (?, ?, '', 1200)`,
		id, username)
	if err == nil {
		return id, true, nil
	}
	// Lost the race: someone else inserted the same username.
	if err := s.db.QueryRow(`SELECT id FROM users WHERE username = ?`, username).Scan(&id); err == nil {
		return id, false, nil
	} else if err != sql.ErrNoRows {
		return "", false, err
	}
	return "", false, ErrUserExists
}

// GetRating returns the user's current rating.
func (s *SQLiteStore) GetRating(userID string) (int, error) {
	var rating int
	if err := s.db.QueryRow(`SELECT COALESCE(rating, 1200) FROM users WHERE id = ?`, userID).Scan(&rating); err != nil {
		return 0, err
	}
	return rating, nil
}

func newID() string {
	b := make([]byte, 16)
	_, _ = rand.Read(b)
	return hex.EncodeToString(b)
}

// SetPassword stores an Argon2id hash for the user.
func (s *SQLiteStore) SetPassword(userID, password string) error {
	hash, err := HashPassword(password)
	if err != nil {
		return err
	}
	res, err := s.db.Exec(`UPDATE users SET password_hash = ? WHERE id = ?`, hash, userID)
	if err != nil {
		return err
	}
	n, _ := res.RowsAffected()
	if n == 0 {
		return ErrUserNotFound
	}
	return nil
}

// CheckPassword verifies the password. Unknown users and bad passwords are
// indistinguishable: both return (false, nil).
func (s *SQLiteStore) CheckPassword(userID, password string) (bool, error) {
	var hash string
	if err := s.db.QueryRow(`SELECT password_hash FROM users WHERE id = ?`, userID).Scan(&hash); err != nil {
		if err == sql.ErrNoRows {
			return false, nil // unknown user
		}
		return false, err
	}
	if hash == "" {
		return false, nil // no password set yet
	}
	return checkPassword(password, hash), nil
}

// CreateSession mints an HMAC session token valid for 30 days.
func (s *SQLiteStore) CreateSession(userID string) (string, time.Time, error) {
	var exists bool
	if err := s.db.QueryRow(`SELECT EXISTS(SELECT 1 FROM users WHERE id = ?)`, userID).Scan(&exists); err != nil {
		return "", time.Time{}, err
	}
	if !exists {
		return "", time.Time{}, ErrUserNotFound
	}
	now := time.Now()
	expiresAt := now.Add(sessionExpiry)
	jti, err := newJti()
	if err != nil {
		return "", time.Time{}, err
	}
	claims := sessionClaims{UID: userID, EXP: expiresAt.UnixMilli(), JTI: jti}
	token, err := newSessionToken(s.secret, claims)
	if err != nil {
		return "", time.Time{}, err
	}
	_, err = s.db.Exec(`INSERT INTO sessions(jti, user_id, expires_at) VALUES (?, ?, ?)`,
		jti, userID, expiresAt.Format(time.RFC3339))
	if err != nil {
		return "", time.Time{}, err
	}
	return token, expiresAt, nil
}

// ValidateSession returns the user id for a valid, unrevoked, unexpired token.
func (s *SQLiteStore) ValidateSession(token string) (string, error) {
	claims, err := parseSessionToken(s.secret, token)
	if err != nil {
		return "", err
	}
	if time.Now().UnixMilli() > claims.EXP {
		return "", ErrSessionExpired
	}
	var userID string
	var revokedAt sql.NullString
	if err := s.db.QueryRow(
		`SELECT user_id, revoked_at FROM sessions WHERE jti = ?`, claims.JTI).Scan(&userID, &revokedAt); err != nil {
		if err == sql.ErrNoRows {
			return "", ErrSessionInvalid
		}
		return "", err
	}
	if revokedAt.Valid {
		return "", ErrSessionRevoked
	}
	return userID, nil
}

// RevokeSession invalidates a token.
func (s *SQLiteStore) RevokeSession(token string) error {
	claims, err := parseSessionToken(s.secret, token)
	if err != nil {
		return err
	}
	res, err := s.db.Exec(`UPDATE sessions SET revoked_at = ? WHERE jti = ? AND revoked_at IS NULL`,
		time.Now().Format(time.RFC3339), claims.JTI)
	if err != nil {
		return err
	}
	n, _ := res.RowsAffected()
	if n == 0 {
		return ErrSessionInvalid
	}
	return nil
}

// RecordResult writes match, moves, rating history, and counters in one
// atomic transaction. An injected failure at any step rolls back everything.
func (s *SQLiteStore) RecordResult(result GameResult) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	defer tx.Rollback()

	// 1. match
	var winnerID interface{} = result.WinnerID
	if result.WinnerID == "" {
		winnerID = nil
	}
	if err := s.recordOp(func() error {
		_, err := tx.Exec(`INSERT INTO matches(id, white_id, black_id, winner_id, reason, ended_at)
			VALUES (?, ?, ?, ?, ?, ?)`,
			result.MatchID, result.WhiteID, result.BlackID, winnerID, result.Reason, time.Now().UTC().Format(time.RFC3339))
		return err
	}); err != nil {
		return err
	}

	// 2. moves
	for _, mv := range result.Moves {
		if err := s.recordOp(func() error {
			_, err := tx.Exec(`INSERT INTO moves(match_id, ply, uci, san, ms_spent)
				VALUES (?, ?, ?, ?, ?)`,
				result.MatchID, mv.Ply, mv.UCI, mv.SAN, mv.MsSpent)
			return err
		}); err != nil {
			return err
		}
	}

	// 3. rating history + 4. counters (one row per user)
	for _, uid := range []string{result.WhiteID, result.BlackID} {
		var rating, wins, losses, draws int
		switch {
		case uid == result.WhiteID:
			rating = result.WhiteElo
			wins, losses, draws = countersFor(result.Reason, uid == result.WinnerID)
		case uid == result.BlackID:
			rating = result.BlackElo
			wins, losses, draws = countersFor(result.Reason, uid == result.WinnerID)
		}
		if err := s.recordOp(func() error {
			_, err := tx.Exec(`INSERT INTO rating_history(user_id, match_id, rating_after)
				VALUES (?, ?, ?)`, uid, result.MatchID, rating)
			return err
		}); err != nil {
			return err
		}
		now := time.Now().UTC().Format(time.RFC3339)
		if err := s.recordOp(func() error {
			_, err := tx.Exec(`INSERT INTO counters(user_id, games_played, wins, losses, draws, updated_at)
				VALUES (?, 1, ?, ?, ?, ?)
				ON CONFLICT(user_id) DO UPDATE SET
					games_played = counters.games_played + 1,
					wins = counters.wins + ?,
					losses = counters.losses + ?,
					draws = counters.draws + ?,
					updated_at = ?`,
				uid, wins, losses, draws, now, wins, losses, draws, now)
			return err
		}); err != nil {
			return err
		}
	}

	return tx.Commit()
}

// recordOp performs one RecordResult step, counting injected failures.
func (s *SQLiteStore) recordOp(fn func() error) error {
	s.mu.Lock()
	s.injectFailCount++
	fail := s.injectFailAt > 0 && s.injectFailCount == s.injectFailAt
	if fail {
		s.injectFailAt = 0 // consume once
	}
	s.mu.Unlock()
	if fail {
		return fmt.Errorf("injected failure")
	}
	return fn()
}

func countersFor(reason string, won bool) (wins, losses, draws int) {
	switch reason {
	case "resignation", "checkmate", "timeout":
		if won {
			return 1, 0, 0
		}
		return 0, 1, 0
	case "draw", "stalemate", "abandonment":
		return 0, 0, 1
	}
	return 0, 0, 0
}

// RecentGames returns the n most recent games for user, ended_at DESC.
func (s *SQLiteStore) RecentGames(userID string, n int) ([]Game, error) {
	rows, err := s.db.Query(`SELECT m.id, m.white_id, m.black_id, m.winner_id, m.reason, m.ended_at
		FROM matches m
		WHERE m.white_id = ? OR m.black_id = ?
		ORDER BY m.ended_at DESC
		LIMIT ?`, userID, userID, n)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var out []Game
	for rows.Next() {
		var g Game
		var winner sql.NullString
		var ended string
		if err := rows.Scan(&g.ID, &g.WhiteID, &g.BlackID, &winner, &g.Reason, &ended); err != nil {
			return nil, err
		}
		g.WinnerID = winner.String
		if t, err := time.Parse(time.RFC3339, ended); err == nil {
			g.EndedAt = t
		}
		out = append(out, g)
	}
	return out, rows.Err()
}
