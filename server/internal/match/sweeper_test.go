package match

import (
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/matchmaking"
)

func TestSweeperPurgesDisconnectedQueueTicket(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	base := time.Now()
	m.now = func() time.Time { return base }
	m.sweeper.SetNow(func() time.Time { return base })
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	if _, err := m.Enqueue("alice", tc, true, 1500, false); err != nil {
		t.Fatalf("enqueue: %v", err)
	}
	m.DisconnectUser("alice")
	m.sweeper.sweep()
	m.lock()
	queued := len(m.queues[tc])
	slot := m.userIndex["alice"]
	m.unlock()
	if queued != 0 {
		t.Errorf("disconnected ticket not purged: %d remain", queued)
	}
	if slot != nil && slot.queued {
		t.Errorf("user index still marked queued after disconnect purge")
	}
}

func TestSweeperExpiresFriendRoom(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	base := time.Now()
	m.now = func() time.Time { return base }
	m.sweeper.SetNow(func() time.Time { return base.Add(friendRoomTTL + time.Minute) })
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	code, err := m.CreateFriendRoom("alice", tc, true, "white")
	if err != nil {
		t.Fatalf("create: %v", err)
	}
	m.sweeper.sweep()
	m.lock()
	_, exists := m.friendRooms[code]
	slot := m.userIndex["alice"]
	m.unlock()
	if exists {
		t.Errorf("expired friend room not removed by sweeper")
	}
	if slot != nil && slot.room != "" {
		t.Errorf("creator still indexed in expired room")
	}
}

func TestSweeperKeepsValidRoomAndTicket(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	base := time.Now()
	m.now = func() time.Time { return base }
	m.sweeper.SetNow(func() time.Time { return base })
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	code, _ := m.CreateFriendRoom("alice", tc, true, "white")
	if _, err := m.Enqueue("bob", tc, true, 1500, false); err != nil {
		t.Fatalf("enqueue: %v", err)
	}
	m.sweeper.sweep()
	m.lock()
	if _, exists := m.friendRooms[code]; !exists {
		t.Errorf("valid friend room was wrongly expired")
	}
	if len(m.queues[tc]) != 1 {
		t.Errorf("valid queue ticket was wrongly purged: %d remain", len(m.queues[tc]))
	}
	m.unlock()
}
