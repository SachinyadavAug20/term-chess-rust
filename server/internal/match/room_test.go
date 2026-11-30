package match

import (
	"strings"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/matchmaking"
)

func TestGenerateRoomCode(t *testing.T) {
	seen := make(map[string]bool)
	for i := 0; i < 1000; i++ {
		code, err := generateRoomCode()
		if err != nil {
			t.Fatalf("generateRoomCode: %v", err)
		}
		if len(code) != friendRoomCodeLen {
			t.Errorf("code len = %d, want %d", len(code), friendRoomCodeLen)
		}
		for _, r := range code {
			if !strings.ContainsRune(crockford, r) {
				t.Errorf("code %q contains invalid rune %q", code, r)
			}
		}
		if seen[code] {
			t.Errorf("duplicate code %q", code)
		}
		seen[code] = true
	}
}

func TestCreateAndJoinFriendRoom(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	now := time.Now()
	m.now = func() time.Time { return now }
	code, err := m.CreateFriendRoom("alice", tc, true, "white")
	if err != nil {
		t.Fatalf("create friend room: %v", err)
	}
	if len(code) != friendRoomCodeLen {
		t.Errorf("code len = %d, want %d", len(code), friendRoomCodeLen)
	}
	// Self-join rejected.
	if _, err := m.JoinFriendRoom(code, "alice"); err != ErrSelfJoin {
		t.Errorf("self-join: got %v, want ErrSelfJoin", err)
	}
	// Third join rejected: bob joins (ok), then charlie rejected.
	if _, err := m.JoinFriendRoom(code, "bob"); err != nil {
		t.Fatalf("bob join: %v", err)
	}
	if _, err := m.JoinFriendRoom(code, "charlie"); err != ErrRoomFull {
		t.Errorf("third join: got %v, want ErrRoomFull", err)
	}
}

func TestJoinExpiredFriendRoom(t *testing.T) {
	m := newTestManager(t, matchmaking.StubStrategy{})
	tc := matchmaking.TimeControl{InitialMS: 60000, IncrementMS: 0}
	now := time.Now()
	m.now = func() time.Time { return now }
	code, err := m.CreateFriendRoom("alice", tc, true, "white")
	if err != nil {
		t.Fatalf("create: %v", err)
	}
	// Expire the room: move now past TTL.
	m.now = func() time.Time { return now.Add(friendRoomTTL + time.Minute) }
	if _, err := m.JoinFriendRoom(code, "bob"); err != ErrRoomExpired {
		t.Errorf("expired join: got %v, want ErrRoomExpired", err)
	}
	// Room should be swept away.
	m.lock()
	if _, exists := m.friendRooms[code]; exists {
		t.Errorf("expired room still present")
	}
	m.unlock()
}
