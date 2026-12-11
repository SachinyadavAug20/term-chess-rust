package match

import (
	"context"
	"reflect"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/matchmaking"
	"github.com/termchess/chess/server/internal/store"
)

// fakeStore implements store.Store and asserts RecordResult is never called
// while the manager lock is held.
type fakeStore struct {
	muHeld     func() bool
	violations chan struct{}
	results    []store.GameResult
	recordMu   sync.Mutex
}

func (f *fakeStore) CreateOrGetUser(string) (string, bool, error) { return "u", true, nil }
func (f *fakeStore) GetRating(string) (int, error)                { return 1200, nil }
func (f *fakeStore) SetPassword(string, string) error             { return nil }
func (f *fakeStore) CheckPassword(string, string) (bool, error)   { return true, nil }
func (f *fakeStore) CreateSession(string) (string, time.Time, error) {
	return "tok", time.Now().Add(time.Hour), nil
}
func (f *fakeStore) ValidateSession(string) (string, error) { return "u", nil }
func (f *fakeStore) RevokeSession(string) error             { return nil }
func (f *fakeStore) RecentGames(string, int) ([]store.Game, error) {
	return nil, nil
}
func (f *fakeStore) Close() error { return nil }

func (f *fakeStore) RecordResult(r store.GameResult) error {
	f.recordMu.Lock()
	f.results = append(f.results, r)
	f.recordMu.Unlock()
	if f.muHeld != nil && f.muHeld() {
		f.violations <- struct{}{}
	}
	return nil
}

func newTestManager(t *testing.T, strategy matchmaking.MatchingStrategy) *GameManager {
	t.Helper()
	st := &fakeStore{violations: make(chan struct{}, 10)}
	m := New(strategy, st, time.Now, nil)
	m.store = st
	return m
}

func TestRegistryFieldsExist(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	v := reflect.ValueOf(m).Elem()
	for _, f := range []string{"activeMatches", "queues", "friendRooms", "userIndex", "matchCounter"} {
		if v.FieldByName(f) == (reflect.Value{}) {
			t.Errorf("registry field %s missing", f)
		}
	}
	if m.activeMatches == nil || m.queues == nil || m.friendRooms == nil || m.userIndex == nil {
		t.Errorf("registry maps must be initialized")
	}
}

func TestMatchCounterMonotonic(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	var ids []MatchID
	var mu sync.Mutex
	var wg sync.WaitGroup
	for i := 0; i < 20; i++ {
		wg.Add(1)
		go func(n int) {
			defer wg.Done()
			mt, _ := m.Enqueue(UserID("u"+string(rune('0'+n%10))), tc, true, 1500, false)
			mu.Lock()
			if mt != nil {
				ids = append(ids, mt.ID())
			}
			mu.Unlock()
		}(i)
	}
	wg.Wait()
	for i := 1; i < len(ids); i++ {
		if ids[i] <= ids[i-1] {
			t.Errorf("match counter not monotonic: %d then %d", ids[i-1], ids[i])
		}
	}
}

func TestConcurrentEnqueuesExactlyFiftyMatches(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	const users = 100
	var wg sync.WaitGroup
	var matched int32
	for i := 0; i < users; i++ {
		wg.Add(1)
		go func(n int) {
			defer wg.Done()
			mt, _ := m.Enqueue(UserID("user"+string(rune('0'+n%10))+string(rune('0'+(n/10)%10))), tc, true, 1500, false)
			if mt != nil {
				atomic.AddInt32(&matched, 1)
			}
		}(i)
	}
	wg.Wait()
	m.flushQueues()
	if stats := m.Stats(); stats.ActiveMatches != users/2 {
		t.Errorf("active matches = %d, want %d", stats.ActiveMatches, users/2)
	}
	if stats := m.Stats(); stats.QueuedPlayers != 0 {
		t.Errorf("stuck tickets: %d still queued", stats.QueuedPlayers)
	}
}

func TestDuplicateUserRejected(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	if _, err := m.Enqueue("alice", tc, true, 1500, false); err != nil {
		t.Fatalf("first enqueue: %v", err)
	}
	if _, err := m.Enqueue("alice", tc, true, 1500, false); err != ErrAlreadyQueued {
		t.Errorf("duplicate enqueue: got %v, want ErrAlreadyQueued", err)
	}
	if err := m.LeaveQueue("alice"); err != nil {
		t.Fatalf("leave queue: %v", err)
	}
	if _, err := m.Enqueue("alice", tc, true, 1500, false); err != nil {
		t.Errorf("re-enqueue after leave: %v", err)
	}
}

func TestShutdown(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	_, _ = m.Enqueue("alice", tc, true, 1500, false)
	mt2, _ := m.Enqueue("bob", tc, true, 1500, false)
	_ = mt2
	var noticed atomic.Int32
	m.emit = func(ev Event) {
		if ev.Type == EventType("server_notice") {
			noticed.Add(1)
		}
	}
	ctx, cancel := context.WithDeadline(context.Background(), time.Now().Add(5*time.Second))
	defer cancel()
	done := make(chan error, 1)
	go func() { done <- m.Shutdown(ctx) }()
	select {
	case err := <-done:
		if err != nil {
			t.Errorf("shutdown returned error: %v", err)
		}
	case <-time.After(6 * time.Second):
		t.Fatal("shutdown did not return within deadline")
	}
	if noticed.Load() == 0 {
		t.Errorf("expected server_notice to be emitted")
	}
	if stats := m.Stats(); stats.ActiveMatches != 0 {
		t.Errorf("matches not aborted: %d remain", stats.ActiveMatches)
	}
}

func TestLockDisciplineStoreNotHeld(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	m.store.(*fakeStore).muHeld = func() bool { return m.muHeld.Load() }
	st := m.store.(*fakeStore)
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	m.Enqueue("alice", tc, true, 1500, false)
	m.Enqueue("bob", tc, true, 1500, false)
	m.flushQueues()
	// Resign one match to trigger RecordResult via handleEvent.
	var mt *Match
	m.lock()
	for _, match := range m.activeMatches {
		mt = match
		break
	}
	m.unlock()
	if mt == nil {
		t.Fatal("no match to resign")
	}
	if _, err := mt.Resign("alice", ""); err != nil {
		t.Fatalf("resign: %v", err)
	}
	// Allow the emit/record to complete.
	time.Sleep(50 * time.Millisecond)
	select {
	case <-st.violations:
		t.Errorf("store was called while manager lock held")
	default:
	}
	if len(st.results) == 0 {
		t.Errorf("expected RecordResult to be invoked")
	}
}
