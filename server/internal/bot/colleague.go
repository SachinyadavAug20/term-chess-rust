// Package bot implements termchess's Champion bot fallback: Legend
// personalities with pluggable evaluation weights, opening books, think-time
// pacing, and in-character chat. The BotColleague plugs into match.Match via
// the existing match.Colleague / ChatMediator interfaces so Match never needs
// any isBot branching.
package bot

import (
	"context"
	"fmt"
	"sync"
	"time"

	"github.com/termchess/chess/server/internal/bot/engine"
	"github.com/termchess/chess/server/internal/chess"
	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/protocol"
)

// BotColleague is a standard match.Colleague that plays moves using a
// personality-driven search engine. Because it satisfies match.Colleague,
// Match treats it identically to a human session: no isBot branching is
// required in match.go.
type BotColleague struct {
	userID      match.UserID
	color       match.Color
	matchRef    *match.Match // the match (also the ChatMediator)
	engine      *engine.Searcher
	personality *Personality

	mu       sync.Mutex
	thinking bool
	ctx      context.Context
	cancel   context.CancelFunc

	quipMu    sync.Mutex
	lastQuip  time.Time
	quipCount int
	greeted   bool
}

var _ match.Colleague = (*BotColleague)(nil)

// NewBotColleague creates a bot colleague for the given legend, colour and
// personality. The match is associated later via SetMatch (it is created by
// the manager and needs the colleague registered first).
func NewBotColleague(userID match.UserID, color match.Color, personality *Personality) *BotColleague {
	return &BotColleague{
		userID:      userID,
		color:       color,
		personality: personality,
		engine:      engine.NewSearcher(personality.Weights, personality.Opening, personality.EngineConfig()),
	}
}

// SetMatch associates the bot with its match. Must be called before Start.
func (b *BotColleague) SetMatch(m *match.Match) {
	b.mu.Lock()
	b.matchRef = m
	b.mu.Unlock()
}

// UserID implements match.Colleague.
func (b *BotColleague) UserID() match.UserID { return b.userID }

// Color implements match.Colleague.
func (b *BotColleague) Color() match.Color { return b.color }

// ReceiveMessage implements match.Colleague. The bot records incoming chat
// (its own quips are echoed back, plus human chat). It does not react to
// chat in this version; quips are emitted proactively by considerMove.
func (b *BotColleague) ReceiveMessage(from match.UserID, text string) {
	b.mu.Lock()
	defer b.mu.Unlock()
	_ = from
	_ = text
}

// ReceiveBoardState implements match.Colleague. The bot reads board state
// directly from the match, so this is a no-op.
func (b *BotColleague) ReceiveBoardState(bs protocol.BoardStateSync) {
	_ = bs
}

// Start launches the bot's move loop. It runs until ctx is cancelled
// (resign, disconnect, timeout, or GameManager.Shutdown).
func (b *BotColleague) Start(ctx context.Context) {
	b.mu.Lock()
	b.ctx, b.cancel = context.WithCancel(ctx)
	b.mu.Unlock()
	go b.run(b.ctx)
}

// Stop cancels the bot's search context.
func (b *BotColleague) Stop() {
	b.mu.Lock()
	if b.cancel != nil {
		b.cancel()
	}
	b.mu.Unlock()
}

func (b *BotColleague) run(ctx context.Context) {
	ticker := time.NewTicker(200 * time.Millisecond)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			b.considerMove(ctx)
		}
	}
}

func (b *BotColleague) considerMove(ctx context.Context) {
	b.mu.Lock()
	if b.thinking {
		b.mu.Unlock()
		return
	}
	b.thinking = true
	b.mu.Unlock()
	defer func() {
		b.mu.Lock()
		b.thinking = false
		b.mu.Unlock()
	}()

	m := b.matchRef
	if m == nil {
		return
	}
	// Snapshot board state (each accessor locks internally).
	fen := m.FEN()
	legal := m.LegalMovesUCI()
	ply := m.Ply()

	if len(legal) == 0 {
		return
	}

	// Greeting on the bot's first move.
	if !b.greeted {
		b.maybeQuip("greeting")
		b.mu.Lock()
		b.greeted = true
		b.mu.Unlock()
	}

	pos, err := chess.ParseFEN(fen)
	if err != nil {
		return
	}
	var moves []chess.Move
	for _, u := range legal {
		mv, err := chess.ParseUCI(u)
		if err != nil {
			continue
		}
		moves = append(moves, mv)
	}
	if len(moves) == 0 {
		return
	}

	res, err := b.engine.BestMove(ctx, pos, moves, ply)
	if err != nil || res.UCI == "" || res.UCI == "0000" {
		return
	}
	// Validate the chosen move is still legal (state may have changed while
	// we searched).
	legalSet := make(map[string]bool, len(legal))
	for _, u := range legal {
		legalSet[u] = true
	}
	if !legalSet[res.UCI] {
		return
	}

	// Emit any in-character quip before moving.
	b.maybeQuip("move")

	msgID := fmt.Sprintf("bot-%s-%d", b.matchRef.ID(), time.Now().UnixNano())
	if _, err := m.ApplyMove(string(b.userID), res.UCI, msgID); err != nil {
		return
	}
	// Broadcast the updated board so the human player sees the bot's move.
	m.BroadcastBoardState()

	// If the move ended the match, say gg.
	if m.Status() != match.StatusInProgress {
		b.sendQuip("gg")
	}
}

// maybeQuip sends an in-character quip subject to rate limits: at most one per
// 30s and at most three per game.
func (b *BotColleague) maybeQuip(kind string) {
	b.quipMu.Lock()
	now := time.Now()
	allowed := b.quipCount < 3 && now.Sub(b.lastQuip) >= 30*time.Second
	if allowed {
		b.lastQuip = now
		b.quipCount++
	}
	b.quipMu.Unlock()
	if !allowed {
		return
	}
	b.matchRef.SendMessage(b.userID, quipText(b.personality, kind))
}

// sendQuip sends a quip without re-checking rate limits (caller is
// responsible). It is invoked by maybeQuip.
func (b *BotColleague) sendQuip(kind string) {
	b.matchRef.SendMessage(b.userID, quipText(b.personality, kind))
}

// quipText returns an in-character line for the given personality and kind.
func quipText(p *Personality, kind string) string {
	switch kind {
	case "greeting":
		return fmt.Sprintf("Hello! I'm %s (%s). Let's play.", p.Name, p.Tag)
	case "gg":
		return "Good game. Well played."
	case "sacrifice":
		return "A sacrifice! You'll regret it."
	case "blunder":
		return "Ooh, that looks like a mistake."
	case "check":
		return "Check!"
	default:
		return "Your move."
	}
}
