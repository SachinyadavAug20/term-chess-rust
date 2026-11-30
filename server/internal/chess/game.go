package chess

import "strings"

// Game is a playable chess position with move history and status.
type Game struct {
	board     *Board
	positions []string // FEN after each ply, starting with the initial position
	history   []moveRecord
}

type moveRecord struct {
	move Move
	san  string
	uci  string
}

// NewGame returns a Game in the standard starting position.
func NewGame() *Game {
	b := NewBoard()
	return &Game{board: b, positions: []string{b.FEN()}}
}

// NewGameFromFEN returns a Game from a FEN string.
func NewGameFromFEN(fen string) (*Game, error) {
	b, err := ParseFEN(fen)
	if err != nil {
		return nil, err
	}
	return &Game{board: b, positions: []string{b.FEN()}}, nil
}

// Board returns the underlying position.
func (g *Game) Board() *Board { return g.board }

// FEN returns the FEN of the current position.
func (g *Game) FEN() string { return g.board.FEN() }

// Side returns the side to move.
func (g *Game) Side() Color { return g.board.Side() }

// LegalMoves returns the legal moves for the side to move.
func (g *Game) LegalMoves() []Move { return g.board.LegalMoves() }

// Status returns the game status.
func (g *Game) Status() GameStatus {
	side := g.board.Side()
	ks := g.board.KingSquare(side)
	inCheck := ks != NoSquare && g.board.IsAttacked(ks, side.Opposite())
	legal := g.LegalMoves()
	noMoves := len(legal) == 0

	if inCheck && noMoves {
		return Checkmate
	}
	if !inCheck && noMoves {
		return Stalemate
	}
	if g.board.HalfmoveClock() >= 100 {
		return DrawFiftyMove
	}
	if g.isThreefold() {
		return DrawThreefold
	}
	if insufficientMaterial(g.board) {
		return DrawInsufficientMaterial
	}
	if inCheck {
		return Check
	}
	return InProgress
}

func (g *Game) isThreefold() bool {
	cur := g.board.FEN()
	n := 0
	for _, f := range g.positions {
		if f == cur {
			n++
		}
	}
	return n >= 3
}

// History returns the applied move records.
func (g *Game) History() []moveRecord {
	out := make([]moveRecord, len(g.history))
	copy(out, g.history)
	return out
}

// SAN returns the Standard Algebraic Notation for move m in the current
// position.
func (g *Game) SAN(m Move) string {
	b := g.board
	p := b.PieceAt(m.From)
	if m.IsCastle() && p.IsKing() {
		if m.To.File() == 6 {
			return "O-O"
		}
		return "O-O-O"
	}
	var sb strings.Builder
	if !p.IsPawn() {
		sb.WriteByte(p.Type.fenChar(White))
	}
	sb.WriteString(g.disambiguate(m))
	if m.IsCapture(b) {
		sb.WriteByte('x')
	}
	sb.WriteString(m.To.String())
	if m.Promotion != None {
		sb.WriteByte('=')
		sb.WriteByte(m.Promotion.fenChar(White))
	}
	nb, err := b.MakeMove(m)
	inCheck := false
	mate := false
	if err == nil {
		mover := b.Side()
		oks := nb.KingSquare(mover.Opposite())
		inCheck = oks != NoSquare && nb.IsAttacked(oks, mover)
		if inCheck {
			mate = len(nb.LegalMoves()) == 0
		}
	}
	if mate {
		sb.WriteByte('#')
	} else if inCheck {
		sb.WriteByte('+')
	}
	return sb.String()
}

// disambiguation returns the file/rank needed to distinguish m from same-type
// same-color pieces that can reach the same destination.
func (g *Game) disambiguate(m Move) string {
	b := g.board
	p := b.PieceAt(m.From)
	ml := &MoveList{}
	PseudoLegalMoves(b, ml)
	var origins []Square
	for i := 0; i < ml.Len(); i++ {
		om := ml.Get(i)
		if om.From == m.From || om.To != m.To {
			continue
		}
		op := b.PieceAt(om.From)
		if !op.Empty() && op.Type == p.Type {
			origins = append(origins, om.From)
		}
	}
	if len(origins) == 0 {
		return ""
	}
	sameFile, sameRank := true, true
	for _, o := range origins {
		if o.File() != m.From.File() {
			sameFile = false
		}
		if o.Rank() != m.From.Rank() {
			sameRank = false
		}
	}
	if !sameFile && !sameRank {
		return m.From.String()
	}
	if !sameFile {
		return string(files[m.From.File()-1])
	}
	if sameRank {
		return ""
	}
	return string(rune('1' + m.From.Rank() - 1))
}

// ParseSAN parses a SAN string in the current position by matching it against
// the SAN of every legal move.
func (g *Game) ParseSAN(san string) (Move, error) {
	for _, m := range g.LegalMoves() {
		if g.SAN(m) == san {
			return m, nil
		}
	}
	return Move{}, ErrIllegalMove
}

// Apply applies legal move m to the game. It is atomic: a rejected move leaves
// FEN() and history unchanged.
func (g *Game) Apply(m Move) error {
	if g.Status().IsTerminal() {
		return ErrGameOver
	}
	var found bool
	for _, lm := range g.LegalMoves() {
		if lm == m {
			found = true
			break
		}
	}
	if !found {
		return ErrIllegalMove
	}
	san := g.SAN(m)
	nb, err := g.board.MakeMove(m)
	if err != nil {
		return ErrIllegalMove
	}
	g.board = nb
	g.positions = append(g.positions, g.board.FEN())
	g.history = append(g.history, moveRecord{move: m, san: san, uci: m.UCI()})
	return nil
}

// ApplyUCI parses a UCI string and applies it if legal.
func (g *Game) ApplyUCI(uci string) error {
	m, err := ParseUCI(uci)
	if err != nil {
		return err
	}
	return g.Apply(m)
}

// SANMove returns the SAN of the last applied move, or "" if none.
func (g *Game) LastSAN() string {
	if len(g.history) == 0 {
		return ""
	}
	return g.history[len(g.history)-1].san
}
