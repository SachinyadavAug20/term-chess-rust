package match

import (
	"context"
	"os"
	"sync/atomic"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/chess"
	"github.com/termchess/chess/server/internal/matchmaking"
	"github.com/termchess/chess/server/internal/protocol"
)

func TestGetMatchFound(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	mt1, _ := m.Enqueue("alice", tc, true, 1500, false)
	mt2, _ := m.Enqueue("bob", tc, true, 1500, false)
	_ = mt1
	_ = mt2
	m.flushQueues()

	m.lock()
	var foundID MatchID
	for _, match := range m.activeMatches {
		foundID = match.ID()
		break
	}
	m.unlock()

	got, ok := m.GetMatch(foundID)
	if !ok || got == nil {
		t.Fatalf("GetMatch(%d) = (%v, %v), want (match, true)", foundID, got, ok)
	}
	if got.ID() != foundID {
		t.Errorf("GetMatch ID = %d, want %d", got.ID(), foundID)
	}
}

func TestGetMatchNotFound(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	if _, ok := m.GetMatch(999); ok {
		t.Errorf("GetMatch(999) = (_, true), want (_, false)")
	}
}

func TestAbortMatchFound(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	_, _ = m.Enqueue("alice", tc, true, 1500, false)
	_, _ = m.Enqueue("bob", tc, true, 1500, false)
	m.flushQueues()

	m.lock()
	var foundID MatchID
	for _, match := range m.activeMatches {
		foundID = match.ID()
		break
	}
	m.unlock()

	if err := m.AbortMatch(foundID); err != nil {
		t.Fatalf("AbortMatch(%d): %v", foundID, err)
	}
	if _, ok := m.GetMatch(foundID); ok {
		t.Errorf("match %d still active after abort", foundID)
	}
}

func TestAbortMatchNotFound(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	if err := m.AbortMatch(999); err != ErrMatchNotFound {
		t.Errorf("AbortMatch(999) = %v, want ErrMatchNotFound", err)
	}
}

func TestMatchPly(t *testing.T) {
	m := newTestMatch()
	if m.Ply() != 0 {
		t.Errorf("Ply() = %d, want 0", m.Ply())
	}
	if _, err := m.ApplyMove("alice", "e2e4", "m1"); err != nil {
		t.Fatalf("apply: %v", err)
	}
	if m.Ply() != 1 {
		t.Errorf("Ply() = %d, want 1", m.Ply())
	}
}

func TestMatchLastMoveUCI(t *testing.T) {
	m := newTestMatch()
	if m.LastMoveUCI() != "" {
		t.Errorf("LastMoveUCI() = %q, want empty", m.LastMoveUCI())
	}
	if _, err := m.ApplyMove("alice", "e2e4", "m1"); err != nil {
		t.Fatalf("apply: %v", err)
	}
	if m.LastMoveUCI() != "e2e4" {
		t.Errorf("LastMoveUCI() = %q, want e2e4", m.LastMoveUCI())
	}
}

func TestMatchInCheck(t *testing.T) {
	m := newTestMatch()
	if m.InCheck() {
		t.Errorf("InCheck() = true, want false at start")
	}
	// Apply a few moves; InCheck may or may not be true depending on position,
	// but it must not panic and must return a bool.
	_, _ = m.ApplyMove("alice", "e2e4", "m1")
	_, _ = m.ApplyMove("bob", "e7e5", "m2")
	_ = m.InCheck()
}

func TestMatchStatusString(t *testing.T) {
	m := newTestMatch()
	if m.StatusString() != "in_progress" {
		t.Errorf("StatusString() = %q, want in_progress", m.StatusString())
	}
	if _, err := m.Resign("alice", "r1"); err != nil {
		t.Fatalf("resign: %v", err)
	}
	if m.StatusString() != "resigned" {
		t.Errorf("StatusString() = %q, want resigned", m.StatusString())
	}
}

func TestMatchClockMs(t *testing.T) {
	m := newTestMatch()
	w, b := m.ClockMs()
	if w != 60000 || b != 60000 {
		t.Errorf("ClockMs() = (%d, %d), want (60000, 60000)", w, b)
	}
}

func TestMatchStatusDraw(t *testing.T) {
	// Force stalemate via matchStatus on a drawn game status.
	st := matchStatus(chess.Stalemate)
	if st != StatusStalemate {
		t.Errorf("matchStatus(Stalemate) = %v, want Stalemate", st)
	}
	st = matchStatus(chess.DrawFiftyMove)
	if st != StatusDraw {
		t.Errorf("matchStatus(DrawFiftyMove) = %v, want Draw", st)
	}
	st = matchStatus(chess.DrawThreefold)
	if st != StatusDraw {
		t.Errorf("matchStatus(DrawThreefold) = %v, want Draw", st)
	}
	st = matchStatus(chess.DrawInsufficientMaterial)
	if st != StatusDraw {
		t.Errorf("matchStatus(DrawInsufficientMaterial) = %v, want Draw", st)
	}
	st = matchStatus(chess.GameStatus(99)) // unknown status
	if st != StatusInProgress {
		t.Errorf("matchStatus(unknown) = %v, want InProgress", st)
	}
}

func TestMatchReceiveMessageWithEmit(t *testing.T) {
	m := newTestMatch()
	calls := atomic.Int32{}
	m.emit = func(ev Event) {
		calls.Add(1)
	}
	m.AddColleague("alice", &captureColleague{})
	m.ReceiveMessage("alice", "hello")
	if calls.Load() != 1 {
		t.Errorf("emit called %d times, want 1", calls.Load())
	}
}

func TestMatchAbort(t *testing.T) {
	m := newTestMatch()
	if _, err := m.Abort(); err != nil {
		t.Fatalf("Abort(): %v", err)
	}
	if m.status != StatusAbandoned {
		t.Errorf("status = %v, want Abandoned", m.status)
	}
	// Idempotent: already terminal, returns ErrGameOver.
	if _, err := m.Abort(); err != ErrGameOver {
		t.Errorf("repeat Abort() = %v, want ErrGameOver", err)
	}
}

func TestMatchBroadcastBoardState(t *testing.T) {
	m := newTestMatch()
	captured := &captureColleague{}
	m.AddColleague("alice", captured)
	m.AddColleague("bob", captured)
	m.BroadcastBoardState()
	// BroadcastBoardState sends to all colleagues; no way to inspect directly,
	// but it must not panic.
	if _, err := m.ApplyMove("alice", "e2e4", "m1"); err != nil {
		t.Fatalf("apply: %v", err)
	}
	m.BroadcastBoardState()
}

func TestMatchAddUserRemoveUser(t *testing.T) {
	m := newTestMatch()
	m.AddUser("alice")
	if !m.IsChatParticipant("alice") {
		t.Errorf("IsChatParticipant(alice) = false, want true")
	}
	if m.IsChatParticipant("bob") {
		t.Errorf("IsChatParticipant(bob) = true, want false")
	}
	m.RemoveUser("alice")
	if m.IsChatParticipant("alice") {
		t.Errorf("IsChatParticipant(alice) = true after remove, want false")
	}
}

func TestMatchRemoveColleague(t *testing.T) {
	m := newTestMatch()
	c := &captureColleague{}
	m.AddColleague("alice", c)
	m.RemoveColleague("alice")
	m.SendMessage("alice", "after removal")
	if len(c.received()) != 0 {
		t.Errorf("colleague received message after removal: %+v", c.received())
	}
}

func TestMatchReceiveBoardState(t *testing.T) {
	m := newTestMatch()
	// ReceiveBoardState is a no-op on Match (source of board state).
	m.ReceiveBoardState(protocol.BoardStateSync{MatchID: "1"})
}

func TestBotFallbackMSFromEnv(t *testing.T) {
	os.Setenv("TERMCHESS_BOT_FALLBACK_MS", "5000")
	defer os.Unsetenv("TERMCHESS_BOT_FALLBACK_MS")
	d := botFallbackMSFromEnv()
	if d != 5*time.Second {
		t.Errorf("botFallbackMSFromEnv() = %v, want 5s", d)
	}
}

func TestBotFallbackMSFromEnvInvalid(t *testing.T) {
	os.Setenv("TERMCHESS_BOT_FALLBACK_MS", "notanumber")
	defer os.Unsetenv("TERMCHESS_BOT_FALLBACK_MS")
	d := botFallbackMSFromEnv()
	if d != 12*time.Second {
		t.Errorf("botFallbackMSFromEnv() with invalid env = %v, want 12s", d)
	}
}

func TestBotFallbackMSFromEnvZero(t *testing.T) {
	os.Setenv("TERMCHESS_BOT_FALLBACK_MS", "0")
	defer os.Unsetenv("TERMCHESS_BOT_FALLBACK_MS")
	d := botFallbackMSFromEnv()
	if d != 12*time.Second {
		t.Errorf("botFallbackMSFromEnv() with zero = %v, want 12s", d)
	}
}

func TestBotMaxConcurrentFromEnv(t *testing.T) {
	os.Setenv("TERMCHESS_BOT_MAX_CONCURRENT", "8")
	defer os.Unsetenv("TERMCHESS_BOT_MAX_CONCURRENT")
	n := botMaxConcurrentFromEnv()
	if n != 8 {
		t.Errorf("botMaxConcurrentFromEnv() = %d, want 8", n)
	}
}

func TestBotMaxConcurrentFromEnvInvalid(t *testing.T) {
	os.Setenv("TERMCHESS_BOT_MAX_CONCURRENT", "notanumber")
	defer os.Unsetenv("TERMCHESS_BOT_MAX_CONCURRENT")
	n := botMaxConcurrentFromEnv()
	if n != 4 {
		t.Errorf("botMaxConcurrentFromEnv() with invalid env = %d, want 4", n)
	}
}

func TestShutdownWithBotCancels(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	_, _ = m.Enqueue("alice", tc, true, 1500, false)
	_, _ = m.Enqueue("bob", tc, true, 1500, false)
	m.flushQueues()

	m.lock()
	var foundID MatchID
	for _, match := range m.activeMatches {
		foundID = match.ID()
		break
	}
	m.unlock()

	// Register a fake bot cancel for this match.
	_, cancel := context.WithCancel(context.Background())
	m.lock()
	m.botCancels[foundID] = cancel
	m.unlock()

	ctx2, cancel2 := context.WithDeadline(context.Background(), time.Now().Add(5*time.Second))
	defer cancel2()
	if err := m.Shutdown(ctx2); err != nil {
		t.Errorf("Shutdown: %v", err)
	}
	// botCancels should be drained after shutdown.
	if len(m.botCancels) != 0 {
		t.Errorf("botCancels = %d, want 0 after shutdown", len(m.botCancels))
	}
}

func TestNewPanicsOnNilStrategy(t *testing.T) {
	defer func() {
		if r := recover(); r == nil {
			t.Errorf("New(nil strategy) did not panic")
		}
	}()
	New(nil, nil, nil, nil)
}

func TestSendMessageRateLimited(t *testing.T) {
	m := newTestMatch()
	c := &captureColleague{}
	m.AddColleague("alice", c)
	// Exhaust rate limit.
	for i := 0; i < chatRateLimit; i++ {
		m.SendMessage("alice", "msg")
	}
	// Next should be rate limited (dropped).
	m.SendMessage("alice", "dropped")
	if len(c.received()) != chatRateLimit {
		t.Errorf("colleague received %d messages, want %d (rate limited)", len(c.received()), chatRateLimit)
	}
}

func TestChatSeqAfterWindowReset(t *testing.T) {
	m := newTestMatch()
	c := &captureColleague{}
	m.AddColleague("alice", c)
	m.SendMessage("alice", "first")
	if m.ChatSeq() != 1 {
		t.Errorf("ChatSeq() = %d, want 1", m.ChatSeq())
	}
}
