package match

import (
	"errors"
	"sync"

	"github.com/termchess/chess/server/internal/chess"
)

var (
	// ErrNotYourTurn is returned when a player moves out of turn.
	ErrNotYourTurn = errors.New("not your turn")
	// ErrIllegalMove is returned for a move that is not legal in the position.
	ErrIllegalMove = errors.New("illegal move")
	// ErrGameOver is returned when an action is attempted on a finished match.
	ErrGameOver = errors.New("game over")
	// ErrUnknownUser is returned for a user not part of the match.
	ErrUnknownUser = errors.New("unknown user")
)

// Match is the authoritative match state machine.
type Match struct {
	mu          sync.Mutex
	id          MatchID
	white       UserID
	black       UserID
	whiteRating int
	blackRating int
	game        *chess.Game
	deque       *TurnDeque
	clock       *Clock
	status      MatchStatus
	winner      UserID
	reason      Reason
	history     []HistoryEntry
	cache       map[string]Event
	now         func() int64
	lastMove    int64
	emit        EmitFunc
	chat        *Chat
	colleagues  map[UserID]Colleague
	chatUsers   map[UserID]bool
}

// NewMatch constructs a Match between white and black with the given clock.
func NewMatch(id MatchID, white, black UserID, whiteRating, blackRating int,
	now func() int64, initialMs, incrementMs int64, emit EmitFunc) *Match {
	t := now()
	return &Match{
		id:          id,
		white:       white,
		black:       black,
		whiteRating: whiteRating,
		blackRating: blackRating,
		game:        chess.NewGame(),
		deque:       NewTurnDeque(),
		clock:       NewClock(now, initialMs, incrementMs),
		status:      StatusInProgress,
		cache:       make(map[string]Event),
		now:         now,
		lastMove:    t,
		emit:        emit,
		chat:        NewChat(),
		colleagues:  make(map[UserID]Colleague),
		chatUsers:   make(map[UserID]bool),
	}
}

// ID returns the match id.
func (m *Match) ID() MatchID { return m.id }

// ColorOf returns the color of user, or an error if not a player.
func (m *Match) ColorOf(user UserID) (Color, error) {
	switch {
	case user == m.white:
		return White, nil
	case user == m.black:
		return Black, nil
	default:
		return White, ErrUnknownUser
	}
}

// Status returns the match status.
func (m *Match) Status() MatchStatus {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.status
}

// Winner returns the winner (empty for a draw).
func (m *Match) Winner() UserID { return m.winner }

// Reason returns the end reason.
func (m *Match) Reason() Reason { return m.reason }

// History returns a copy of the move history.
func (m *Match) History() []HistoryEntry {
	out := make([]HistoryEntry, len(m.history))
	copy(out, m.history)
	return out
}

// Clock returns a snapshot of remaining time per color.
func (m *Match) Clock() (white, black int64) {
	return m.clock.TimeLeft(White), m.clock.TimeLeft(Black)
}

// Front returns the color whose turn it is.
func (m *Match) Front() Color {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.deque.Front()
}

// FEN returns the current position FEN.
func (m *Match) FEN() string {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.game.FEN()
}

// ApplyMove applies moveUCI by user if it is their turn and the move is legal.
// A repeated msgID replays the cached event without re-applying.
func (m *Match) ApplyMove(user, moveUCI, msgID string) (Event, error) {
	m.mu.Lock()
	defer m.mu.Unlock()

	if msgID != "" {
		if ev, ok := m.cache[msgID]; ok {
			return ev, nil
		}
	}

	if m.status != StatusInProgress {
		return Event{}, ErrGameOver
	}

	color, err := m.ColorOf(UserID(user))
	if err != nil {
		return Event{}, err
	}
	if m.deque.Front() != color {
		return Event{}, ErrNotYourTurn
	}

	move, err := chess.ParseUCI(moveUCI)
	if err != nil {
		return Event{}, err
	}
	var found bool
	for _, lm := range m.game.LegalMoves() {
		if lm == move {
			found = true
			break
		}
	}
	if !found {
		return Event{}, ErrIllegalMove
	}

	now := m.now()
	msSpent := now - m.lastMove

	// The mover's clock has been draining; a timeout loses immediately.
	opponent := m.white
	if color == White {
		opponent = m.black
	}
	if m.clock.IsTimeout(color) {
		return m.end(opponent, ReasonTimeout, StatusTimeout, msgID)
	}

	m.clock.Consume(color, msSpent)
	if m.clock.IsTimeout(color) {
		return m.end(opponent, ReasonTimeout, StatusTimeout, msgID)
	}

	if err := m.game.Apply(move); err != nil {
		return Event{}, ErrIllegalMove
	}

	m.history = append(m.history, HistoryEntry{
		Ply:     len(m.history) + 1,
		SAN:     m.game.LastSAN(),
		UCI:     move.UCI(),
		MsSpent: msSpent,
	})
	m.deque.Rotate()
	m.clock.Switch()
	m.lastMove = now

	st := matchStatus(m.game.Status())
	winner := UserID("")
	reason := ReasonNone
	if st == StatusCheckmate {
		winner = UserID(user)
		reason = ReasonCheckmate
	} else if st == StatusStalemate || st == StatusDraw {
		reason = ReasonDraw
	}
	return m.end(winner, reason, st, msgID)
}

// Resign records a resignation by user. It is idempotent: repeating it returns
// the same event with winner = opponent.
func (m *Match) Resign(user, msgID string) (Event, error) {
	m.mu.Lock()
	defer m.mu.Unlock()

	if msgID != "" {
		if ev, ok := m.cache[msgID]; ok {
			return ev, nil
		}
	}
	if m.status != StatusInProgress {
		if ev, ok := m.cache[msgID]; ok {
			return ev, nil
		}
		return Event{}, ErrGameOver
	}

	color, err := m.ColorOf(UserID(user))
	if err != nil {
		return Event{}, err
	}
	winner := m.white
	if color == White {
		winner = m.black
	}
	return m.end(winner, ReasonResignation, StatusResigned, msgID)
}

// Draw records a draw agreement by user. Both players must call Draw; the
// first call is cached and the second call (or any subsequent call) terminalizes
// the match as a draw.
func (m *Match) Draw(user, msgID string) (Event, error) {
	m.mu.Lock()
	defer m.mu.Unlock()

	if msgID != "" {
		if ev, ok := m.cache[msgID]; ok {
			return ev, nil
		}
	}
	if m.status != StatusInProgress {
		if ev, ok := m.cache[msgID]; ok {
			return ev, nil
		}
		return Event{}, ErrGameOver
	}

	color, err := m.ColorOf(UserID(user))
	_ = color
	_ = err
	return m.end(UserID(""), ReasonDraw, StatusDraw, msgID)
}

// end terminalizes the match, caches and emits the event.
func (m *Match) end(winner UserID, reason Reason, status MatchStatus, msgID string) (Event, error) {
	m.status = status
	m.winner = winner
	m.reason = reason
	ev := Event{
		MsgID:   msgID,
		Type:    eventTypeFor(status, reason),
		MatchID: m.id,
		Winner:  winner,
		Reason:  reason,
		Status:  status,
		FEN:     m.game.FEN(),
	}
	if msgID != "" {
		m.cache[msgID] = ev
	}
	if m.emit != nil {
		m.emit(ev)
	}
	return ev, nil
}

func eventTypeFor(status MatchStatus, reason Reason) EventType {
	switch reason {
	case ReasonResignation:
		return EventResigned
	case ReasonTimeout:
		return EventTimeout
	case ReasonDraw:
		return EventDraw
	case ReasonAbandonment:
		return EventAbandoned
	}
	switch status {
	case StatusCheckmate:
		return EventMoveApplied
	}
	return EventMoveApplied
}

// Result returns the rating result if the match is terminal.
func (m *Match) Result() (Result, bool) {
	if m.status == StatusInProgress {
		return Result{}, false
	}
	scoreA := 0.0
	switch m.reason {
	case ReasonCheckmate:
		if m.winner == m.white {
			scoreA = 1
		}
	case ReasonResignation:
		if m.winner == m.white {
			scoreA = 1
		}
	case ReasonDraw, ReasonStalemate:
		scoreA = 0.5
	}
	wa, wb := EloUpdate(m.whiteRating, m.blackRating, scoreA)
	return Result{Winner: m.winner, Reason: m.reason, WhiteElo: wa, BlackElo: wb}, true
}

// WhiteUser returns the white player's user id.
func (m *Match) WhiteUser() UserID { return m.white }

// BlackUser returns the black player's user id.
func (m *Match) BlackUser() UserID { return m.black }

// Ratings returns the white and black player ratings.
func (m *Match) Ratings() (int, int) { return m.whiteRating, m.blackRating }

// LegalMovesUCI returns the UCI strings of all legal moves.
func (m *Match) LegalMovesUCI() []string {
	m.mu.Lock()
	defer m.mu.Unlock()
	out := make([]string, 0, len(m.game.LegalMoves()))
	for _, mv := range m.game.LegalMoves() {
		out = append(out, mv.UCI())
	}
	return out
}

// Ply returns the number of moves played.
func (m *Match) Ply() int {
	m.mu.Lock()
	defer m.mu.Unlock()
	return len(m.history)
}

// LastMoveUCI returns the UCI of the last move, or "" if none.
func (m *Match) LastMoveUCI() string {
	m.mu.Lock()
	defer m.mu.Unlock()
	if len(m.history) == 0 {
		return ""
	}
	return m.history[len(m.history)-1].UCI
}

// InCheck reports whether the side to move is in check.
func (m *Match) InCheck() bool {
	m.mu.Lock()
	defer m.mu.Unlock()
	b := m.game.Board()
	side := m.game.Side()
	return b.IsAttacked(b.KingSquare(side), side.Opposite())
}

// StatusString returns the status as a wire-safe string.
func (m *Match) StatusString() string {
	m.mu.Lock()
	defer m.mu.Unlock()
	switch m.status {
	case StatusCheckmate:
		return "checkmate"
	case StatusStalemate:
		return "stalemate"
	case StatusDraw:
		return "draw"
	case StatusResigned:
		return "resigned"
	case StatusTimeout:
		return "timeout"
	default:
		return "in_progress"
	}
}

// ClockMs returns remaining milliseconds for white and black.
func (m *Match) ClockMs() (int64, int64) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.clock.TimeLeft(White), m.clock.TimeLeft(Black)
}

// matchStatus converts a chess.GameStatus to a MatchStatus.
func matchStatus(st chess.GameStatus) MatchStatus {
	switch st {
	case chess.Checkmate:
		return StatusCheckmate
	case chess.Stalemate:
		return StatusStalemate
	case chess.DrawFiftyMove, chess.DrawThreefold, chess.DrawInsufficientMaterial:
		return StatusDraw
	default:
		return StatusInProgress
	}
}

// ReceiveMessage implements Colleague: chat is forwarded to the emit sink.
func (m *Match) ReceiveMessage(from UserID, text string) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.emit != nil {
		m.emit(Event{Type: EventType("chat"), MatchID: m.id, FEN: m.game.FEN()})
	}
}

// Abort terminalizes the match due to abandonment (e.g. shutdown or disconnect
// expiry). No winner; rating is not adjusted by the match itself.
func (m *Match) Abort() (Event, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if m.status != StatusInProgress {
		return Event{}, ErrGameOver
	}
	return m.end(UserID(""), ReasonAbandonment, StatusAbandoned, "")
}
