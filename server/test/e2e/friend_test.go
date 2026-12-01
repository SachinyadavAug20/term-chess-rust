package e2e

import (
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
)

func TestFriendRoomCreateJoinResignAndCodeReuse(t *testing.T) {
	hs, srv, st, mgr := newE2EServer(t)
	alice := dialE2E(t, hs)
	bob := dialE2E(t, hs)
	carol := dialE2E(t, hs)
	alice.auth("alice")
	bob.auth("bob")
	carol.auth("carol")

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}

	// Alice creates a friend room and receives a shareable code.
	alice.send("create_friend_room", protocol.CreateFriendRoom{
		TimeControl: tc,
		ColorPref:   "white",
		Rated:       boolPtr(true),
	})
	ev := alice.readEventOfType("friend_room_created", 120*time.Second)
	room := ev.Payload.(protocol.FriendRoomCreated)
	if room.Code == "" {
		t.Fatalf("expected a friend room code, got %+v", ev.Payload)
	}

	// Bob joins the room and is paired with Alice.
	bob.send("join_friend_room", protocol.JoinFriendRoom{Code: room.Code})
	ev = bob.readEventOfType("match_found", 120*time.Second)
	mf := ev.Payload.(protocol.MatchFound)
	if mf.MatchID == "" {
		t.Fatalf("expected match_found on join, got %+v", ev.Payload)
	}
	matchID := mf.MatchID

	// Bob resigns; the game ends for both players.
	bob.send("resign", protocol.Resign{MatchID: matchID})
	ev = alice.readEventOfType("game_over", 120*time.Second)
	if ev.Payload.(protocol.GameOver).Reason != "resignation" {
		t.Fatalf("expected resignation game_over for alice, got %+v", ev.Payload)
	}
	ev = bob.readEventOfType("game_over", 120*time.Second)
	if ev.Payload.(protocol.GameOver).Reason != "resignation" {
		t.Fatalf("expected resignation game_over for bob, got %+v", ev.Payload)
	}

	// The room code cannot be reused: a third client joining the same code
	// is rejected.
	carol.send("join_friend_room", protocol.JoinFriendRoom{Code: room.Code})
	ev = carol.readEventOfType("error", 120*time.Second)
	if ev.Envelope.Type != "error" {
		t.Fatalf("expected error on code reuse, got %s: %+v", ev.Envelope.Type, ev.Payload)
	}

	alice.close()
	bob.close()
	carol.close()
	stop(t, hs, srv, mgr, st)
}
