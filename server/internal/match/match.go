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
func (m *Match) Status() MatchStatus { return m.status }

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
func (m *Match) Front() Color { return m.deque.Front() }

// FEN returns the current position FEN.
func (m *Match) FEN() string { return m.game.FEN() }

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

// AddUser / RemoveUser satisfy ChatMediator on behalf of the match (delegated
// to the emit sink in TICKET-10).
func (m *Match) AddUser(user UserID)    {}
func (m *Match) RemoveUser(user UserID) {}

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
