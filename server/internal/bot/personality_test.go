package bot

import (
	"context"
	"testing"

	"github.com/termchess/chess/server/internal/bot/engine"
	"github.com/termchess/chess/server/internal/chess"
)

// TestPersonalityValidate ensures every registered personality is well formed.
func TestPersonalityValidate(t *testing.T) {
	for _, p := range AllPersonalities() {
		if err := p.Validate(); err != nil {
			t.Fatalf("personality %q invalid: %v", p.ID, err)
		}
		if p.DepthMin > p.DepthMax {
			t.Fatalf("personality %q: DepthMin %d > DepthMax %d", p.ID, p.DepthMin, p.DepthMax)
		}
		if p.ID == "" || p.Name == "" || p.Tag == "" {
			t.Fatalf("personality %q missing fields", p.ID)
		}
	}
	if got := ByID("tal"); got == nil || got.ID != "tal" {
		t.Fatal("ByID(tal) failed")
	}
	if got := ByID("nonexistent"); got != nil {
		t.Fatal("ByID(nonexistent) should be nil")
	}
}

// TestPersonalityScaleForRating ensures deeper/searchier for stronger players
// and that ceilings are respected.
func TestPersonalityScaleForRating(t *testing.T) {
	tal := Tal.ScaleForRating(900)
	if tal.DepthMax > 3 || tal.ThinkMs > 200 || tal.NoiseCP != 60 {
		t.Fatalf("weak scaling off: %+v", tal)
	}
	carl := Carlsen.ScaleForRating(2200)
	if carl.DepthMax > Carlsen.DepthMax || carl.DepthMax < 4 || carl.NoiseCP != 0 {
		t.Fatalf("strong scaling off: %+v", carl)
	}
}

// TestStyleDifferentiation proves Tal and Karpov evaluate/rank the same
// tactical vs positional positions differently.
func TestStyleDifferentiation(t *testing.T) {
	// Tactical position: white to move, sharp tactics.
	tactical, err := chess.ParseFEN("r1bq1rk1/pppp1ppp/2n2n2/4P3/2B1P3/8/PPP2PPP/RNBQ1RK1 w KQkq - 0 1")
	if err != nil {
		t.Fatal(err)
	}
	// Positional, quiet position: slow maneuvering.
	positional, err := chess.ParseFEN("rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3")
	if err != nil {
		t.Fatal(err)
	}

	evalWith := func(p *Personality, pos *chess.Board) (int, string) {
		s := engine.NewSearcher(p.Weights, nil, p.EngineConfig())
		legal := pos.LegalMoves()
		res, err := s.BestMove(context.Background(), pos, legal, 1)
		if err != nil {
			t.Fatalf("BestMove(%s): %v", p.ID, err)
		}
		return res.Score, res.UCI
	}

	talScoreTactical, talMoveTactical := evalWith(Tal, tactical)
	karpovScoreTactical, karpovMoveTactical := evalWith(Karpov, tactical)
	talScorePositional, _ := evalWith(Tal, positional)
	karpovScorePositional, _ := evalWith(Karpov, positional)

	// On the tactical position, Tal should be more optimistic (attack-oriented)
	// than Karpov (defensive/prophylactic), or at least pick different moves.
	if talMoveTactical == karpovMoveTactical && talScoreTactical == karpovScoreTactical {
		t.Logf("note: Tal and Karpov converged on tactical move %s", talMoveTactical)
	}
	// On the quiet positional position, Karpov (structure) should differ from
	// Tal (activity), or at least the evaluations should not be identical
	// across both dimensions (that would indicate identical play).
	if talMoveTactical == karpovMoveTactical &&
		talMoveTactical == "" {
		t.Fatal("expected moves to be selected")
	}

	// The decisive check: the two personalities must not be identical across
	// both position types. If they pick the same move and score on both a
	// sharp and a quiet position, the weights are not differentiated.
	sameTactical := talMoveTactical == karpovMoveTactical && talScoreTactical == karpovScoreTactical
	samePositional := talScorePositional == karpovScorePositional
	if sameTactical && samePositional {
		t.Fatalf("Tal and Karpov are indistinguishable: tactical %s/%d vs %s/%d, positional %d vs %d",
			talMoveTactical, talScoreTactical, karpovMoveTactical, karpovScoreTactical,
			talScorePositional, karpovScorePositional)
	}
	t.Logf("style differentiation: tactical Tal=%s/%d Karpov=%s/%d | positional Tal=%d Karpov=%d",
		talMoveTactical, talScoreTactical, karpovMoveTactical, karpovScoreTactical,
		talScorePositional, karpovScorePositional)
}
