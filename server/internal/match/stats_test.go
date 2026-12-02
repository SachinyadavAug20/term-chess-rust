package match

import (
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/matchmaking"
)

func TestStats(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	s := m.Stats()
	if s.ActiveMatches != 0 || s.QueuedPlayers != 0 || s.FriendRooms != 0 {
		t.Errorf("empty stats = %+v", s)
	}
	m.Enqueue("alice", tc, true, 1500, false)
	m.Enqueue("bob", tc, true, 1500, false)
	m.flushQueues()
	m.CreateFriendRoom("carol", tc, true, "white")
	s = m.Stats()
	if s.ActiveMatches != 1 || s.QueuedPlayers != 0 || s.FriendRooms != 1 {
		t.Errorf("stats = %+v", s)
	}
	_ = time.Now
}
