package match

import (
	"regexp"
	"sync"
	"time"
	"unicode/utf8"
)

const (
	chatHistoryCap = 200
	chatMaxRunes   = 500
	chatRateLimit  = 3 // messages per second per user
	chatRateWindow = time.Second
)

var ansiRe = regexp.MustCompile(`\x1b\[[0-9;]*[A-Za-z]|\x1b\][^\x07]*\x07|\x1b[()][AB012]|\x1b`)

// ChatEntry is a single chat message persisted in a match's history.
type ChatEntry struct {
	Seq  int
	From UserID
	Text string
	At   time.Time
}

// Chat is the per-match chat state: monotonic sequence, bounded history,
// rune clamping, ANSI/control stripping, and a per-user message rate limit.
type Chat struct {
	mu      sync.Mutex
	seq     int
	history []ChatEntry
	msgs    map[UserID][]time.Time
}

// NewChat returns an empty Chat.
func NewChat() *Chat {
	return &Chat{msgs: make(map[UserID][]time.Time)}
}

// Send clamps, strips, rate-limits, and records a chat message. It returns the
// assigned sequence number and the sanitized text, or allowed=false when the
// sender is rate limited (the message is dropped).
func (c *Chat) Send(from UserID, text string) (seq int, out string, allowed bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	now := time.Now()
	times := c.msgs[from]
	var recent []time.Time
	for _, t := range times {
		if now.Sub(t) < chatRateWindow {
			recent = append(recent, t)
		}
	}
	if len(recent) >= chatRateLimit {
		c.msgs[from] = recent
		return 0, "", false
	}
	recent = append(recent, now)
	c.msgs[from] = recent
	c.seq++
	out = clampText(stripText(text))
	c.history = append(c.history, ChatEntry{Seq: c.seq, From: from, Text: out, At: now})
	if len(c.history) > chatHistoryCap {
		c.history = c.history[len(c.history)-chatHistoryCap:]
	}
	return c.seq, out, true
}

// clampText truncates to chatMaxRunes runes.
func clampText(s string) string {
	if utf8.RuneCountInString(s) <= chatMaxRunes {
		return s
	}
	return string([]rune(s)[:chatMaxRunes])
}

// stripText removes ANSI escape sequences and control characters.
func stripText(s string) string {
	s = ansiRe.ReplaceAllString(s, "")
	var b []rune
	for _, r := range s {
		if r < 0x20 || r == 0x7f {
			continue
		}
		b = append(b, r)
	}
	return string(b)
}

// Seq returns the current sequence number.
func (c *Chat) Seq() int {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.seq
}

// History returns a copy of the chat history.
func (c *Chat) History() []ChatEntry {
	c.mu.Lock()
	defer c.mu.Unlock()
	out := make([]ChatEntry, len(c.history))
	copy(out, c.history)
	return out
}
