// Package engine provides a pure-Golang chess search engine. The transposition
// table caches search results by Zobrist hash to avoid re-searching positions
// reached by transpositions.
package engine

import (
	"sync"

	"github.com/termchess/chess/server/internal/chess"
)

// ttEntry is a cached search result for a position at a given depth.
type ttEntry struct {
	hash  uint64
	depth int
	score int
	flag  int        // 1=upper, 2=lower, 3=exact
	move  chess.Move // best move (not strictly used here)
}

// TT is a fixed-size, hash-replacement transposition table.
type TT struct {
	mu   sync.Mutex
	size int
	tab  []*ttEntry
	mask uint64
}

// NewTT creates a transposition table of approximately sizeMB megabytes.
func NewTT(sizeMB int) *TT {
	entries := sizeMB * 1024 * 1024 / 64 // ~64 bytes per entry
	if entries < 1024 {
		entries = 1024
	}
	pow2 := 1
	for pow2*2 <= entries {
		pow2 *= 2
	}
	return &TT{
		size: pow2,
		tab:  make([]*ttEntry, pow2),
		mask: uint64(pow2 - 1),
	}
}

// probe looks up a cached entry. ok is true only if the entry matches the hash
// and its stored bound is usable for the given alpha/beta window.
func (t *TT) probe(hash uint64, depth, alpha, beta int) (*ttEntry, bool) {
	t.mu.Lock()
	defer t.mu.Unlock()
	e := t.tab[hash&t.mask]
	if e == nil || e.hash != hash {
		return nil, false
	}
	if e.depth < depth {
		return nil, false
	}
	switch e.flag {
	case 3: // exact
		return e, true
	case 1: // upper bound
		if e.score <= alpha {
			return e, true
		}
	case 2: // lower bound
		if e.score >= beta {
			return e, true
		}
	}
	return nil, false
}

// record stores a search result, always replacing (simple replacement scheme).
func (t *TT) record(hash uint64, depth, score, origAlpha, beta, flag int) {
	t.mu.Lock()
	defer t.mu.Unlock()
	slot := hash & t.mask
	old := t.tab[slot]
	// Always replace; depth is the tie-breaker for usefulness.
	if old == nil || depth >= old.depth {
		t.tab[slot] = &ttEntry{
			hash:  hash,
			depth: depth,
			score: score,
			flag:  flag,
		}
	}
}

// Clear resets the table.
func (t *TT) Clear() {
	t.mu.Lock()
	for i := range t.tab {
		t.tab[i] = nil
	}
	t.mu.Unlock()
}
