// Package bot implements termchess's Champion bot fallback: Legend
// personalities with pluggable evaluation weights, opening books, think-time
// pacing, and in-character chat. The BotColleague plugs into match.Match via
// the existing match.Colleague / ChatMediator interfaces so Match never needs
// any isBot branching.
package bot

import (
	"fmt"

	"github.com/termchess/chess/server/internal/bot/engine"
)

// Personality is a pluggable Champion playing style. All fields are pure data.
type Personality struct {
	ID      string // "tal", "karpov", "fischer", "carlsen", "anand", "morphy"
	Name    string // "Mikhail Tal", ...
	Tag     string // "The Magician from Riga", ...
	Opening engine.OpeningBook
	Weights engine.EvalWeights

	// Search budget scaled by the human player's rating.
	DepthMin int // minimum plies
	DepthMax int // maximum plies
	ThinkMs  int // target think time per move (ms)
	NoiseCP  int // centipawn noise before root move selection (0 = deterministic)
}

// AllPersonalities returns every Champion in a stable order.
func AllPersonalities() []*Personality {
	return []*Personality{
		Tal,
		Karpov,
		Fischer,
		Carlsen,
		Anand,
		Morphy,
	}
}

// ByID looks up a personality by id.
func ByID(id string) *Personality {
	for _, p := range AllPersonalities() {
		if p.ID == id {
			return p
		}
	}
	return nil
}

// Validate checks that the personality is internally consistent.
func (p *Personality) Validate() error {
	if p.ID == "" {
		return fmt.Errorf("personality missing id")
	}
	if p.DepthMax < 1 {
		return fmt.Errorf("personality %q: DepthMax must be >= 1", p.ID)
	}
	if p.DepthMin < 1 {
		p.DepthMin = 1
	}
	if p.DepthMin > p.DepthMax {
		p.DepthMin = p.DepthMax
	}
	if p.ThinkMs < 0 {
		p.ThinkMs = 0
	}
	if p.NoiseCP < 0 {
		p.NoiseCP = 0
	}
	return nil
}

// ScaleForRating returns a copy of the personality with search depth,
// think time and noise scaled to the human player's rating so a weaker
// player is not crushed and a stronger player gets a real fight.
func (p *Personality) ScaleForRating(rating int) *Personality {
	out := *p
	switch {
	case rating < 1200:
		out.DepthMin = 2
		out.DepthMax = 3
		out.ThinkMs = 200
		out.NoiseCP = 60
	case rating < 1600:
		out.DepthMin = 3
		out.DepthMax = 4
		out.ThinkMs = 400
		out.NoiseCP = 40
	case rating < 2000:
		out.DepthMin = 3
		out.DepthMax = 4
		out.ThinkMs = 600
		out.NoiseCP = 20
	default:
		out.DepthMin = 4
		out.DepthMax = 5
		out.ThinkMs = 800
		out.NoiseCP = 0
	}
	// Never exceed the personality's own ceiling.
	if out.DepthMax > p.DepthMax {
		out.DepthMax = p.DepthMax
	}
	if out.DepthMin > out.DepthMax {
		out.DepthMin = out.DepthMax
	}
	return &out
}

// EngineConfig converts the personality into an engine search config.
func (p *Personality) EngineConfig() engine.Config {
	return engine.Config{
		DepthMin: p.DepthMin,
		DepthMax: p.DepthMax,
		ThinkMs:  p.ThinkMs,
		NoiseCP:  p.NoiseCP,
		Quiesce:  true,
		TTSizeMB: 4,
	}
}

// ---- The six Champions -----------------------------------------------------

// Tal: sacrificial, king-attack oriented, sharp Sicilian/King's Indian.
var Tal = &Personality{
	ID:   "tal",
	Name: "Mikhail Tal",
	Tag:  "The Magician from Riga",
	Opening: engine.OpeningBook{
		"e2e4":      []string{"c7c5", "e7e5"},
		"e2e4 c7c5": []string{"g1f3", "d2d4"},
		"e2e4 e7e5": []string{"f1c4", "g1f3"},
		"d2d4 d7d5": []string{"c1f4", "c2c4"},
	},
	Weights: engine.EvalWeights{
		Material:      90,
		KingSafety:    50,
		PieceActivity: 40,
		PawnStructure: 5,
		BishopPair:    20,
		OpenFiles:     30,
		Prophylaxis:   5,
		EndgameKing:   15,
		PassedPawn:    10,
		Tempo:         5,
	},
	DepthMin: 3,
	DepthMax: 4,
	ThinkMs:  500,
	NoiseCP:  30,
}

// Karpov: prophylactic, structure-oriented, Caro-Kann/Queen's Gambit.
var Karpov = &Personality{
	ID:   "karpov",
	Name: "Anatoly Karpov",
	Tag:  "The Boa Constrictor",
	Opening: engine.OpeningBook{
		"e2e4":      []string{"c7c6", "e7e6"},
		"d2d4":      []string{"d7d5", "g8f6"},
		"d2d4 d7d5": []string{"c1f4", "e2e3"},
		"e2e4 c7c6": []string{"d2d4", "g1f3"},
	},
	Weights: engine.EvalWeights{
		Material:      105,
		KingSafety:    35,
		PieceActivity: 10,
		PawnStructure: 25,
		BishopPair:    20,
		OpenFiles:     10,
		Prophylaxis:   40,
		EndgameKing:   20,
		PassedPawn:    15,
		Tempo:         2,
	},
	DepthMin: 3,
	DepthMax: 4,
	ThinkMs:  600,
	NoiseCP:  15,
}

// Fischer: classical precision, bishop-pair, open-file rooks, 1.e4 Ruy Lopez.
var Fischer = &Personality{
	ID:   "fischer",
	Name: "Bobby Fischer",
	Tag:  "Classical Precision",
	Opening: engine.OpeningBook{
		"e2e4":      []string{"e7e5", "c7c5"},
		"e2e4 e7e5": []string{"f1b5", "f1c4"},
		"d2d4 d7d5": []string{"c1f4", "c2c4"},
		"e2e4 c7c5": []string{"g1f3", "d2d4"},
	},
	Weights: engine.EvalWeights{
		Material:      100,
		KingSafety:    30,
		PieceActivity: 20,
		PawnStructure: 20,
		BishopPair:    40,
		OpenFiles:     30,
		Prophylaxis:   15,
		EndgameKing:   25,
		PassedPawn:    15,
		Tempo:         3,
	},
	DepthMin: 3,
	DepthMax: 4,
	ThinkMs:  700,
	NoiseCP:  10,
}

// Carlsen: balanced, endgame grinder, avoids draws, squeezes edges.
var Carlsen = &Personality{
	ID:   "carlsen",
	Name: "Magnus Carlsen",
	Tag:  "The Universal Grinder",
	Opening: engine.OpeningBook{
		"d2d4":      []string{"d7d5", "g8f6", "e7e6"},
		"e2e4":      []string{"e7e5", "c7c5"},
		"d2d4 d7d5": []string{"c1f4", "c2c4", "e2e3"},
		"e2e4 e7e5": []string{"g1f3", "f1c4"},
	},
	Weights: engine.EvalWeights{
		Material:      100,
		KingSafety:    25,
		PieceActivity: 20,
		PawnStructure: 20,
		BishopPair:    25,
		OpenFiles:     20,
		Prophylaxis:   20,
		EndgameKing:   40,
		PassedPawn:    25,
		Tempo:         2,
	},
	DepthMin: 3,
	DepthMax: 5,
	ThinkMs:  900,
	NoiseCP:  5,
}

// Anand: fast think-time, sharp tactics, piece coordination, 1.e4/Semi-Slav.
var Anand = &Personality{
	ID:   "anand",
	Name: "Viswanathan Anand",
	Tag:  "The Lightning Kid",
	Opening: engine.OpeningBook{
		"e2e4":      []string{"e7e5", "c7c5"},
		"d2d4":      []string{"d7d5", "g8f6"},
		"e2e4 e7e5": []string{"g1f3", "f1c4"},
		"d2d4 d7d5": []string{"c1f4", "c2c4", "e2e3"},
	},
	Weights: engine.EvalWeights{
		Material:      95,
		KingSafety:    25,
		PieceActivity: 35,
		PawnStructure: 15,
		BishopPair:    25,
		OpenFiles:     20,
		Prophylaxis:   15,
		EndgameKing:   20,
		PassedPawn:    15,
		Tempo:         8,
	},
	DepthMin: 2,
	DepthMax: 4,
	ThinkMs:  300,
	NoiseCP:  25,
}

// Morphy: rapid development, central control, gambit-friendly (Evans/Italian/KG).
var Morphy = &Personality{
	ID:   "morphy",
	Name: "Paul Morphy",
	Tag:  "The Pride of New Orleans",
	Opening: engine.OpeningBook{
		"e2e4":      []string{"e7e5", "c7c5"},
		"e2e4 e7e5": []string{"f1c4", "g1f3"},
		"f1c4":      []string{"g8f6", "b8c6"},
		"d2d4":      []string{"d7d5", "g8f6"},
	},
	Weights: engine.EvalWeights{
		Material:      85,
		KingSafety:    20,
		PieceActivity: 30,
		PawnStructure: 5,
		BishopPair:    15,
		OpenFiles:     25,
		Prophylaxis:   5,
		EndgameKing:   10,
		PassedPawn:    10,
		Tempo:         10,
	},
	DepthMin: 2,
	DepthMax: 3,
	ThinkMs:  250,
	NoiseCP:  50,
}
