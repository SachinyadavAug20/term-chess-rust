package bot

import (
	"context"
	"testing"

	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/protocol"
)

func TestBotColleagueBasicMethods(t *testing.T) {
	p := ByID("carlsen")
	if p == nil {
		t.Fatal("ByID(carlsen) returned nil")
	}
	b := NewBotColleague("bot:carlsen", match.Black, p)
	if b.UserID() != "bot:carlsen" {
		t.Errorf("UserID() = %q, want bot:carlsen", b.UserID())
	}
	if b.Color() != match.Black {
		t.Errorf("Color() = %v, want Black", b.Color())
	}

	m := match.NewMatch(1, "alice", "bot:carlsen", 1500, 1500,
		func() int64 { return 100000 }, 60000, 0, nil)
	b.SetMatch(m)

	b.ReceiveMessage("alice", "hello")
	b.ReceiveBoardState(protocol.BoardStateSync{MatchID: "1"})

	b.Start(context.Background())
	b.Stop()
}

func TestBotColleagueAllPersonalities(t *testing.T) {
	pers := AllPersonalities()
	if len(pers) == 0 {
		t.Fatal("AllPersonalities returned empty")
	}
	for _, p := range pers {
		if p.ID == "" {
			t.Errorf("personality with empty ID")
		}
		if p.Name == "" {
			t.Errorf("personality %s has empty name", p.ID)
		}
		b := NewBotColleague(match.UserID("bot:"+p.ID), match.White, p)
		if b.UserID() != match.UserID("bot:"+p.ID) {
			t.Errorf("UserID mismatch")
		}
	}
}
