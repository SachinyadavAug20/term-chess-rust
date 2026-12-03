package match

import (
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/protocol"
)

type captureColleague struct {
	mu       sync.Mutex
	messages []struct {
		from UserID
		text string
	}
}

func (c *captureColleague) ReceiveMessage(from UserID, text string) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.messages = append(c.messages, struct {
		from UserID
		text string
	}{from, text})
}

func (c *captureColleague) ReceiveBoardState(bs protocol.BoardStateSync) {
	_ = bs
}

func (c *captureColleague) received() []struct {
	from UserID
	text string
} {
	c.mu.Lock()
	defer c.mu.Unlock()
	out := make([]struct {
		from UserID
		text string
	}, len(c.messages))
	copy(out, c.messages)
	return out
}

func TestMatchImplementsChatContracts(t *testing.T) {
	m := newTestMatch()
	var c Colleague = m
	c.ReceiveMessage("alice", "hello")
	if m.status != StatusInProgress {
		t.Errorf("chat should not end match: %v", m.status)
	}
}

func TestChatIsolationPerMatch(t *testing.T) {
	m1 := newTestMatch()
	m2 := newTestMatch()
	c1 := &captureColleague{}
	c2 := &captureColleague{}
	m1.AddColleague("alice", c1)
	m2.AddColleague("bob", c2)

	m1.SendMessage("alice", "hello from m1")
	m2.SendMessage("bob", "hello from m2")

	got1 := c1.received()
	got2 := c2.received()
	if len(got1) != 1 || got1[0].text != "hello from m1" || got1[0].from != "alice" {
		t.Errorf("m1 chat = %+v", got1)
	}
	if len(got2) != 1 || got2[0].text != "hello from m2" || got2[0].from != "bob" {
		t.Errorf("m2 chat = %+v", got2)
	}
}

func TestChatSeqMonotonicAndHistoryCap(t *testing.T) {
	m := newTestMatch()
	c := &captureColleague{}
	m.AddColleague("alice", c)
	m.AddColleague("bob", c)
	for i := 0; i < 250; i++ {
		m.chat.mu.Lock()
		m.chat.msgs["alice"] = nil
		m.chat.mu.Unlock()
		m.SendMessage("alice", "msg")
	}
	hist := m.ChatHistory()
	if len(hist) != chatHistoryCap {
		t.Errorf("history len = %d, want %d", len(hist), chatHistoryCap)
	}
	if hist[0].Seq != 250-chatHistoryCap+1 {
		t.Errorf("first seq = %d, want %d", hist[0].Seq, 250-chatHistoryCap+1)
	}
	seq := m.ChatSeq()
	if seq != 250 {
		t.Errorf("seq = %d, want 250", seq)
	}
}

func TestChatClampAndStrip(t *testing.T) {
	m := newTestMatch()
	c := &captureColleague{}
	m.AddColleague("alice", c)
	long := strings.Repeat("x", 600)
	m.SendMessage("alice", "\x1b[31m"+long+"\x1b[0m\x01")
	got := c.received()
	if len(got) != 1 {
		t.Fatalf("expected 1 message, got %d", len(got))
	}
	if len(got[0].text) > chatMaxRunes {
		t.Errorf("text not clamped: %d runes", len(got[0].text))
	}
	if strings.Contains(got[0].text, "\x1b") || strings.Contains(got[0].text, "\x01") {
		t.Errorf("ANSI/control not stripped: %q", got[0].text)
	}
}

func TestChatRateLimit(t *testing.T) {
	m := newTestMatch()
	c := &captureColleague{}
	m.AddColleague("alice", c)
	allowed := 0
	for i := 0; i < 5; i++ {
		_, _, ok := m.chat.Send("alice", "msg")
		if ok {
			allowed++
		}
	}
	if allowed != chatRateLimit {
		t.Errorf("allowed = %d, want %d", allowed, chatRateLimit)
	}
	if len(m.ChatHistory()) != chatRateLimit {
		t.Errorf("history = %d, want %d", len(m.ChatHistory()), chatRateLimit)
	}
	// After the window expires, more are allowed.
	m.chat.mu.Lock()
	m.chat.msgs = map[UserID][]time.Time{}
	m.chat.mu.Unlock()
	if _, _, ok := m.chat.Send("alice", "after"); !ok {
		t.Errorf("should be allowed after window reset")
	}
}
