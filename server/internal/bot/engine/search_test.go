package engine

import (
	"context"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/chess"
)

func TestSearcherFindsLegalMove(t *testing.T) {
	pos := chess.NewBoard()
	s := NewSearcher(DefaultWeights, nil, Config{DepthMin: 2, DepthMax: 3, ThinkMs: 200, Quiesce: true})
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	res, err := s.BestMove(ctx, pos, pos.LegalMoves(), 1)
	if err != nil {
		t.Fatalf("BestMove: %v", err)
	}
	if res.UCI == "0000" {
		t.Fatal("expected a legal move, got null")
	}
	// Verify the returned move is actually legal.
	found := false
	for _, m := range pos.LegalMoves() {
		if m.UCI() == res.UCI {
			found = true
			break
		}
	}
	if !found {
		t.Fatalf("returned move %s is not legal", res.UCI)
	}
	if res.Nodes == 0 {
		t.Fatal("expected nodes > 0")
	}
}

func TestSearcherRespectsContextCancellation(t *testing.T) {
	pos := chess.NewBoard()
	s := NewSearcher(DefaultWeights, nil, Config{DepthMin: 1, DepthMax: 6, ThinkMs: 5000, Quiesce: true})
	ctx, cancel := context.WithCancel(context.Background())
	cancel() // cancel immediately
	res, err := s.BestMove(ctx, pos, pos.LegalMoves(), 1)
	if err == nil {
		t.Fatal("expected context cancellation error")
	}
	if res.UCI != "0000" && len(pos.LegalMoves()) > 0 {
		t.Logf("cancelled search returned %s (acceptable if no time)", res.UCI)
	}
}

func TestSearcherConservativeEval(t *testing.T) {
	// Starting position static evaluation should be roughly balanced.
	pos := chess.NewBoard()
	s := NewSearcher(DefaultWeights, nil, Config{DepthMin: 3, DepthMax: 4, ThinkMs: 500, Quiesce: true})
	static := s.evaluate(pos)
	if static < -150 || static > 150 {
		t.Fatalf("opening static eval %dcp outside expected range", static)
	}
	// And a search should not swing absurdly from the start.
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	res, err := s.BestMove(ctx, pos, pos.LegalMoves(), 1)
	if err != nil {
		t.Fatalf("BestMove: %v", err)
	}
	if math_abs(res.Score) > 2000 {
		t.Fatalf("search score %dcp implausible from start", res.Score)
	}
}

func math_abs(x int) int {
	if x < 0 {
		return -x
	}
	return x
}

func TestSearcherDeterministic(t *testing.T) {
	pos := chess.NewBoard()
	makeSearch := func() string {
		s := NewSearcher(DefaultWeights, nil, Config{DepthMin: 3, DepthMax: 3, ThinkMs: 500, Quiesce: true, NoiseCP: 0})
		ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		res, err := s.BestMove(ctx, pos, pos.LegalMoves(), 1)
		if err != nil {
			t.Fatalf("BestMove: %v", err)
		}
		return res.UCI
	}
	a := makeSearch()
	b := makeSearch()
	if a != b {
		t.Fatalf("deterministic search gave different moves: %s vs %s", a, b)
	}
}

func TestSearcherNullMove(t *testing.T) {
	pos := chess.NewBoard()
	s := NewSearcher(DefaultWeights, nil, Config{DepthMin: 1, DepthMax: 1, ThinkMs: 100, Quiesce: false})
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	// A position with no legal moves isn't reachable from start; test a
	// degenerate single-move situation by restricting legal list.
	legal := pos.LegalMoves()
	if len(legal) == 0 {
		t.Skip("start position has legal moves")
	}
	res, err := s.BestMove(ctx, pos, legal[:1], 1)
	if err != nil {
		t.Fatalf("BestMove: %v", err)
	}
	if res.UCI != legal[0].UCI() {
		t.Fatalf("expected %s, got %s", legal[0].UCI(), res.UCI)
	}
}

func BenchmarkNegamax(b *testing.B) {
	pos := chess.NewBoard()
	s := NewSearcher(DefaultWeights, nil, Config{DepthMin: 4, DepthMax: 4, ThinkMs: 10000, Quiesce: true, NoiseCP: 0})
	legal := pos.LegalMoves()
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		if _, err := s.BestMove(ctx, pos, legal, 1); err != nil {
			b.Fatal(err)
		}
	}
}

func BenchmarkQuiescence(b *testing.B) {
	// A tactical position: white to move, lots of captures.
	pos, err := chess.ParseFEN("r1bq1rk1/pppp1ppp/2n2n2/4P3/2B1P3/8/PPP2PPP/RNBQ1RK1 w KQkq - 0 1")
	if err != nil {
		b.Fatal(err)
	}
	s := NewSearcher(DefaultWeights, nil, Config{DepthMin: 1, DepthMax: 1, ThinkMs: 10000, Quiesce: true})
	legal := pos.LegalMoves()
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		if _, err := s.BestMove(ctx, pos, legal, 1); err != nil {
			b.Fatal(err)
		}
	}
}
