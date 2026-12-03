package ws

import (
	"testing"

	"github.com/termchess/chess/server/internal/protocol"
)

func boolPtr(b bool) *bool { return &b }

func TestCreateBotMatch(t *testing.T) {
	hs, _ := newWSServer(t)
	ca := dialWS(t, hs)
	defer ca.close()
	ca.auth("alice", nil, nil)

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	ca.send("create_bot_match", protocol.CreateBotMatch{
		LegendID:    "carlsen",
		TimeControl: tc,
		ColorPref:   "white",
		Rated:       boolPtr(false),
	})
	ev := ca.readEvent()
	if ev.Envelope.Type != "match_found" {
		t.Fatalf("expected match_found, got %s: %+v", ev.Envelope.Type, ev.Payload)
	}
	mf := ev.Payload.(protocol.MatchFound)
	if mf.MatchID == "" {
		t.Fatalf("empty match id")
	}
	if !mf.Opponent.IsBot {
		t.Fatalf("expected is_bot=true")
	}
	if mf.Opponent.LegendID != "carlsen" {
		t.Fatalf("expected legend carlsen, got %s", mf.Opponent.LegendID)
	}
	if mf.Opponent.StyleTag == "" {
		t.Fatalf("expected style tag, got empty")
	}

	// Alice plays e2e4; bot replies.
	ca.send("make_move", protocol.MakeMove{MatchID: mf.MatchID, From: "e2", To: "e4"})
	var bs protocol.BoardStateSync
	for i := 0; i < 10; i++ {
		ev := ca.readEvent()
		if ev.Envelope.Type == "board_state_sync" {
			bs = ev.Payload.(protocol.BoardStateSync)
			if bs.Ply >= 2 {
				break
			}
		}
	}
	if bs.Ply != 2 {
		t.Fatalf("expected ply 2 after bot reply, got %d", bs.Ply)
	}

	// Alice resigns.
	ca.send("resign", protocol.Resign{MatchID: mf.MatchID})
	for i := 0; i < 10; i++ {
		ev := ca.readEvent()
		if ev.Envelope.Type == "game_over" {
			goEv := ev.Payload.(protocol.GameOver)
			if goEv.Reason != "resignation" {
				t.Fatalf("expected resignation, got %s", goEv.Reason)
			}
			break
		}
	}
}

func TestCreateBotMatchUnknownLegend(t *testing.T) {
	hs, _ := newWSServer(t)
	ca := dialWS(t, hs)
	defer ca.close()
	ca.auth("alice", nil, nil)

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	ca.send("create_bot_match", protocol.CreateBotMatch{
		LegendID:    "no-such-legend",
		TimeControl: tc,
		ColorPref:   "white",
		Rated:       boolPtr(false),
	})
	ev := ca.readEvent()
	if ev.Envelope.Type != "error" {
		t.Fatalf("expected error, got %s: %+v", ev.Envelope.Type, ev.Payload)
	}
}

func TestCreateFriendRoom(t *testing.T) {
	hs, _ := newWSServer(t)
	ca := dialWS(t, hs)
	defer ca.close()
	ca.auth("alice", nil, nil)

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	ca.send("create_friend_room", protocol.CreateFriendRoom{
		TimeControl: tc,
		ColorPref:   "white",
		Rated:       boolPtr(false),
	})
	ev := ca.readEvent()
	if ev.Envelope.Type != "friend_room_created" {
		t.Fatalf("expected friend_room_created, got %s: %+v", ev.Envelope.Type, ev.Payload)
	}
	p := ev.Payload.(protocol.FriendRoomCreated)
	if p.Code == "" {
		t.Fatalf("empty room code")
	}
}

func TestJoinFriendRoom(t *testing.T) {
	hs, _ := newWSServer(t)
	ca := dialWS(t, hs)
	cb := dialWS(t, hs)
	defer ca.close()
	defer cb.close()
	ca.auth("alice", nil, nil)
	cb.auth("bob", nil, nil)

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	ca.send("create_friend_room", protocol.CreateFriendRoom{
		TimeControl: tc,
		ColorPref:   "white",
		Rated:       &[]bool{false}[0],
	})
	ev := ca.readEvent()
	if ev.Envelope.Type != "friend_room_created" {
		t.Fatalf("expected friend_room_created, got %s", ev.Envelope.Type)
	}
	code := ev.Payload.(protocol.FriendRoomCreated).Code

	cb.send("join_friend_room", protocol.JoinFriendRoom{Code: code})
	evB := cb.readEvent()
	if evB.Envelope.Type != "match_found" {
		t.Fatalf("expected match_found for bob, got %s: %+v", evB.Envelope.Type, evB.Payload)
	}
	mfB := evB.Payload.(protocol.MatchFound)
	if mfB.MatchID == "" {
		t.Fatalf("empty match id for bob")
	}
	// Alice's session should also be linked to the match via the manager.
	_ = mfB
}

func TestQueueLeave(t *testing.T) {
	hs, _ := newWSServer(t)
	ca := dialWS(t, hs)
	defer ca.close()
	ca.auth("alice", nil, nil)

	tc := protocol.TimeControl{InitialMS: 60000, IncrementMS: 0}
	ca.send("queue_join", protocol.QueueJoin{TimeControl: tc, Rated: boolPtr(true)})
	ca.send("queue_leave", protocol.QueueLeave{})
}

func TestResumeMatch(t *testing.T) {
	hs, _ := newWSServer(t)
	ca := dialWS(t, hs)
	defer ca.close()
	ca.auth("alice", nil, nil)

	ca.send("resume_match", protocol.ResumeMatch{MatchID: "999"})
	ev := ca.readEvent()
	_ = ev
}

func TestServerHandlerNotNil(t *testing.T) {
	srv := &Server{
		addr:       "127.0.0.1:0",
		logger:     nil,
		metrics:    nil,
		version:    "test",
		commit:     "abc",
		authSecret: []byte("secret"),
	}
	if srv.Handler() == nil {
		t.Fatal("Handler() returned nil")
	}
}
