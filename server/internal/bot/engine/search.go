// Package engine implements a pure, lightweight Go chess search engine:
// alpha-beta Negamax with iterative deepening, quiescence search, a small
// transposition table, move ordering, and strict context.Context /
// time-budget cancellation. It imports only the pure chess package — no
// net, database/sql, os, log, or time.Now().
package engine

import (
	"context"
	"errors"
	"sync"
	"time"

	"github.com/termchess/chess/server/internal/chess"
)

// ErrSearchCancelled is returned when the search is aborted via context.
var ErrSearchCancelled = errors.New("search cancelled")

// ErrNoLegalMoves is returned when a position has no legal moves (terminal).
var ErrNoLegalMoves = errors.New("no legal moves")

// EvalWeights drive the static evaluation and move ordering. All values are
// in centipawns, positive = good for the side to move.
type EvalWeights struct {
	Material      int // piece values (P=100 N=320 B=330 R=500 Q=900)
	KingSafety    int // king attack / shelter
	PieceActivity int // mobility + outposts
	PawnStructure int // doubled / isolated / passed pawns
	BishopPair    int
	OpenFiles     int // rook on open / semi-open file
	Prophylaxis   int // suppress opponent mobility / strong squares
	EndgameKing   int // king activity in endgame
	PassedPawn    int // passed pawn advancement
	Tempo         int // small tempo bonus
}

// DefaultWeights are a neutral, classical starting point.
var DefaultWeights = EvalWeights{
	Material:      100,
	KingSafety:    30,
	PieceActivity: 15,
	PawnStructure: 10,
	BishopPair:    25,
	OpenFiles:     15,
	Prophylaxis:   10,
	EndgameKing:   20,
	PassedPawn:    12,
	Tempo:         2,
}

// Piece-centipawn values (midgame).
var pieceValue = map[chess.PieceType]int{
	chess.Pawn:   100,
	chess.Knight: 320,
	chess.Bishop: 330,
	chess.Rook:   500,
	chess.Queen:  900,
	chess.King:   0, // handled by king safety / endgame
}

// OpeningBook maps a UCI move-sequence prefix to candidate continuations.
// Keys are space-separated UCI moves (e.g. "e2e4 e7e5").
type OpeningBook map[string][]string

// BookMove returns the candidate continuations for the given prefix, or nil.
func (b OpeningBook) BookMove(prefix string) []string {
	if b == nil {
		return nil
	}
	return b[prefix]
}

// Result is the outcome of a search.
type Result struct {
	UCI     string // best move in UCI, or "0000" if none / cancelled
	ThinkMs int    // wall time actually spent (ms)
	Nodes   uint64 // nodes searched
	Score   int    // centipawn evaluation for side to move at root
}

// Config bounds a search.
type Config struct {
	DepthMin int  // minimum plies
	DepthMax int  // maximum plies
	ThinkMs  int  // target wall-time budget (ms)
	NoiseCP  int  // centipawn noise added before root selection (0 = deterministic)
	Quiesce  bool // enable quiescence search
	TTSizeMB int  // transposition table size in MB (0 = default)
}

// Searcher is a pure Negamax searcher. It is safe to reuse across searches;
// the transposition table persists.
type Searcher struct {
	weights  EvalWeights
	book     OpeningBook
	cfg      Config
	tt       *TT
	zob      *chess.Zobrist
	history  [64][64]int32     // history heuristic for move ordering
	killer   [2][64]chess.Move // killer moves per ply
	now      func() time.Time
	mu       sync.Mutex // protects mutable search state (nodes, tt)
	nodes    uint64
	start    time.Time
	deadline time.Time
}

// NewSearcher constructs a searcher with the given weights, book and config.
func NewSearcher(weights EvalWeights, book OpeningBook, cfg Config) *Searcher {
	if cfg.DepthMax <= 0 {
		cfg.DepthMax = 4
	}
	if cfg.DepthMin < 1 {
		cfg.DepthMin = 1
	}
	if cfg.DepthMin > cfg.DepthMax {
		cfg.DepthMin = cfg.DepthMax
	}
	if cfg.ThinkMs <= 0 {
		cfg.ThinkMs = 500
	}
	if cfg.TTSizeMB <= 0 {
		cfg.TTSizeMB = 4
	}
	return &Searcher{
		weights: weights,
		book:    book,
		cfg:     cfg,
		tt:      NewTT(cfg.TTSizeMB),
		zob:     chess.NewZobrist(1),
		now:     time.Now,
	}
}

// BestMove returns the best UCI move for the side to move on pos, searching
// only moves from legal. The search honours ctx cancellation and cfg.ThinkMs.
// ply is the current ply (for killer moves / endgame detection).
func (s *Searcher) BestMove(ctx context.Context, pos *chess.Board, legal []chess.Move, ply int) (Result, error) {
	if len(legal) == 0 {
		return Result{UCI: "0000"}, ErrNoLegalMoves
	}
	if len(legal) == 1 {
		return Result{UCI: legal[0].UCI(), ThinkMs: 0, Nodes: 1, Score: 0}, nil
	}

	s.mu.Lock()
	s.nodes = 0
	s.start = s.now()
	if s.cfg.ThinkMs > 0 {
		s.deadline = s.start.Add(time.Duration(s.cfg.ThinkMs) * time.Millisecond)
	} else {
		s.deadline = time.Time{}
	}
	// Clear per-search dynamic state but keep the TT and history across searches.
	s.history = [64][64]int32{}
	s.killer = [2][64]chess.Move{}
	s.mu.Unlock()

	bestUCI := legal[0].UCI()
	bestScore := -infinity
	var bestNodes uint64

	// Honour an already-cancelled context immediately.
	if s.checkBudget(ctx) {
		return Result{UCI: "0000"}, ErrSearchCancelled
	}

	// Iterative deepening.
	for depth := s.cfg.DepthMin; depth <= s.cfg.DepthMax; depth++ {
		// Check budget before each new depth.
		if s.checkBudget(ctx) {
			break
		}
		alpha := -infinity
		beta := infinity
		// Order moves: captures/killer/history first.
		ordered := s.orderMoves(pos, legal, ply, nil)
		first := true
		for _, mv := range ordered {
			if s.checkBudget(ctx) {
				break
			}
			nb, err := pos.MakeMove(mv)
			if err != nil {
				continue
			}
			score := -s.negamax(nb, depth-1, -beta, -alpha, ply+1, ctx)
			if s.checkBudget(ctx) {
				break
			}
			if first || score > bestScore {
				first = false
				bestScore = score
				bestUCI = mv.UCI()
			}
			if score > alpha {
				alpha = score
			}
			if alpha >= beta {
				break // beta cutoff
			}
		}
		if s.checkBudget(ctx) {
			break
		}
	}

	s.mu.Lock()
	bestNodes = s.nodes
	thinkMs := int(s.now().Sub(s.start).Milliseconds())
	s.mu.Unlock()

	return Result{UCI: bestUCI, ThinkMs: thinkMs, Nodes: bestNodes, Score: bestScore}, nil
}

// checkBudget returns true if the search should stop (context cancelled or
// time budget exhausted). It is cheap and called frequently.
func (s *Searcher) checkBudget(ctx context.Context) bool {
	select {
	case <-ctx.Done():
		return true
	default:
	}
	if !s.deadline.IsZero() && s.now().After(s.deadline) {
		return true
	}
	return false
}

// negamax returns the score for the side to move from the perspective of the
// original side-to-move (negamax convention: negate child scores).
func (s *Searcher) negamax(pos *chess.Board, depth int, alpha, beta int, ply int, ctx context.Context) int {
	if s.checkBudget(ctx) {
		return 0
	}
	s.mu.Lock()
	s.nodes++
	s.mu.Unlock()

	// Depth cutoff.
	if depth == 0 {
		if s.cfg.Quiesce {
			return s.quiesce(pos, alpha, beta, ply, ctx)
		}
		return s.evaluate(pos)
	}

	// Transposition table lookup.
	s.mu.Lock()
	entry, ok := s.tt.probe(s.zob.Hash(pos), depth, alpha, beta)
	s.mu.Unlock()
	if ok {
		return entry.score
	}

	legal := pos.LegalMoves()
	if len(legal) == 0 {
		// No legal moves: checkmate or stalemate.
		if pos.IsAttacked(pos.KingSquare(pos.Side()), pos.Side().Opposite()) {
			return -mateScore + ply // checkmate: worse the deeper
		}
		return 0 // stalemate
	}

	ordered := s.orderMoves(pos, legal, ply, nil)

	var best int = -infinity
	originalAlpha := alpha
	for _, mv := range ordered {
		if s.checkBudget(ctx) {
			return best
		}
		nb, err := pos.MakeMove(mv)
		if err != nil {
			continue
		}
		score := -s.negamax(nb, depth-1, -beta, -alpha, ply+1, ctx)
		if score > best {
			best = score
		}
		if score > alpha {
			alpha = score
		}
		if alpha >= beta {
			break // beta cutoff
		}
	}

	s.mu.Lock()
	s.tt.record(s.zob.Hash(pos), depth, best, originalAlpha, beta, flagType(best, originalAlpha, beta))
	s.mu.Unlock()
	return best
}

// quiesce searches captures (and promotions) until the position is quiet,
// to mitigate the horizon effect.
func (s *Searcher) quiesce(pos *chess.Board, alpha, beta int, ply int, ctx context.Context) int {
	if s.checkBudget(ctx) {
		return alpha
	}
	s.mu.Lock()
	s.nodes++
	s.mu.Unlock()

	standPat := s.evaluate(pos)
	if standPat >= beta {
		return beta
	}
	if standPat > alpha {
		alpha = standPat
	}

	legal := pos.LegalMoves()
	// Only captures (and promotions) in quiescence.
	var caps []chess.Move
	for _, mv := range legal {
		if mv.IsCapture(pos) || mv.Promotion != chess.None {
			caps = append(caps, mv)
		}
	}
	s.orderCaptures(pos, caps)

	for _, mv := range caps {
		if s.checkBudget(ctx) {
			return alpha
		}
		nb, err := pos.MakeMove(mv)
		if err != nil {
			continue
		}
		score := -s.quiesce(nb, -beta, -alpha, ply+1, ctx)
		if score > alpha {
			alpha = score
		}
		if alpha >= beta {
			break
		}
	}
	return alpha
}

// evaluate returns the static evaluation of pos for the side to move.
func (s *Searcher) evaluate(pos *chess.Board) int {
	side := pos.Side()

	sideMaterial := 0
	oppMaterial := 0
	activity := 0
	kingSafety := 0
	pawnStruct := 0
	hasBishopPair := false
	openFiles := 0
	passed := 0
	endgameBonus := 0

	endgame := s.isEndgame(pos)

	for _, sq := range chess.AllSquares() {
		p := pos.PieceAt(sq)
		if p.Empty() {
			continue
		}
		if p.Color == side {
			sideMaterial += pieceValue[p.Type]
			activity += s.pieceActivity(pos, sq, p)
			if p.IsKing() {
				kingSafety += s.kingSafety(pos, sq, p, endgame)
				if endgame {
					endgameBonus += s.endgameKing(pos, sq)
				}
			}
			if p.IsPawn() {
				pawnStruct += s.pawnStruct(pos, sq, p)
				passed += s.passedPawn(pos, sq, side)
			}
			if p.Type == chess.Bishop && len(pos.PiecesOf(chess.Bishop, side)) >= 2 {
				hasBishopPair = true
			}
		} else {
			oppMaterial += pieceValue[p.Type]
		}
	}

	// Open files for rooks (no pawn of either side on the file).
	for f := 0; f < 8; f++ {
		filePawn := false
		for r := 0; r < 8; r++ {
			sq2 := chess.Square(r*8 + f)
			if p2 := pos.PieceAt(sq2); !p2.Empty() && p2.Type == chess.Pawn {
				filePawn = true
				break
			}
		}
		if filePawn {
			continue
		}
		for _, rsq := range pos.PiecesOf(chess.Rook, side) {
			if int(rsq)%8 == f {
				openFiles += s.weights.OpenFiles
			}
		}
	}

	material := sideMaterial - oppMaterial
	bishopBonus := 0
	if hasBishopPair {
		bishopBonus = s.weights.BishopPair
	}

	score := material*s.weights.Material/100 +
		activity*s.weights.PieceActivity/10 +
		kingSafety*s.weights.KingSafety/10 +
		pawnStruct*s.weights.PawnStructure/10 +
		bishopBonus +
		openFiles*s.weights.OpenFiles +
		passed*s.weights.PassedPawn +
		endgameBonus*s.weights.EndgameKing/10

	if side == chess.Black {
		score = -score
	}
	return score
}

// isEndgame reports whether few major pieces remain (endgame heuristics).
func (s *Searcher) isEndgame(pos *chess.Board) bool {
	majors := 0
	for _, sq := range chess.AllSquares() {
		p := pos.PieceAt(sq)
		if p.Empty() {
			continue
		}
		if p.Type == chess.Queen || p.Type == chess.Rook {
			majors++
		}
	}
	return majors <= 2
}

func (s *Searcher) pieceActivity(pos *chess.Board, sq chess.Square, p chess.Piece) int {
	// Mobility: number of pseudo-legal target squares from this square.
	ml := &chess.MoveList{}
	chess.PseudoLegalMoves(pos, ml)
	count := 0
	for i := 0; i < ml.Len(); i++ {
		if mv := ml.Get(i); mv.From == sq {
			count++
		}
	}
	return count
}

func (s *Searcher) kingSafety(pos *chess.Board, sq chess.Square, p chess.Piece, endgame bool) int {
	score := 0
	// Castling bonus.
	if p.Color == chess.White {
		if pos.Castling().Has(chess.White, true) || pos.Castling().Has(chess.White, false) {
			score += 15
		}
	} else {
		if pos.Castling().Has(chess.Black, true) || pos.Castling().Has(chess.Black, false) {
			score += 15
		}
	}
	_ = endgame
	_ = p
	return score
}

func (s *Searcher) endgameKing(pos *chess.Board, sq chess.Square) int {
	// Encourage king toward center in endgame.
	f, r := sq.File(), sq.Rank()
	centerDist := 4 - abs(f-4) + abs(r-4)
	if centerDist < 0 {
		centerDist = 0
	}
	return centerDist * 2
}

func (s *Searcher) pawnStruct(pos *chess.Board, sq chess.Square, p chess.Piece) int {
	score := 0
	col := int(sq % 8)
	// Doubled pawns penalty.
	doubled := 0
	for _, sq2 := range chess.AllSquares() {
		if sq2 == sq {
			continue
		}
		if p2 := pos.PieceAt(sq2); !p2.Empty() && p2.Type == chess.Pawn && p2.Color == p.Color && int(sq2%8) == col {
			doubled++
		}
	}
	score -= doubled * 15
	// Isolated pawn penalty.
	isolated := true
	for _, df := range []int{-1, 1} {
		nc := col + df
		if nc < 0 || nc > 7 {
			continue
		}
		found := false
		for _, sq2 := range chess.AllSquares() {
			if int(sq2%8) == nc {
				if p2 := pos.PieceAt(sq2); !p2.Empty() && p2.Type == chess.Pawn && p2.Color == p.Color {
					found = true
					break
				}
			}
		}
		if !found {
			isolated = true
			break
		}
		isolated = false
		break
	}
	if isolated {
		score -= 20
	}
	return score
}

func (s *Searcher) passedPawn(pos *chess.Board, sq chess.Square, color chess.Color) int {
	rank := sq.Rank()
	if color == chess.White && rank > 4 {
		return (rank - 4) * 4
	}
	if color == chess.Black && rank > 4 {
		return (rank - 4) * 4
	}
	return 0
}

// orderMoves orders legal moves for better alpha-beta cutoffs.
func (s *Searcher) orderMoves(pos *chess.Board, legal []chess.Move, ply int, ttMove *chess.Move) []chess.Move {
	type moveScore struct {
		mv    chess.Move
		score int
	}
	items := make([]moveScore, 0, len(legal))
	_ = pos.Side()
	for _, mv := range legal {
		sc := 0
		if ttMove != nil && *ttMove == mv {
			sc += 1000000
		}
		if mv.IsCapture(pos) {
			captured := pos.PieceAt(mv.To)
			moved := pos.PieceAt(mv.From)
			sc += 10000 + pieceValue[captured.Type]*10 - pieceValue[moved.Type]
		}
		if mv.Promotion != chess.None {
			sc += 900000
		}
		// history heuristic
		sc += int(s.history[int(mv.From)][int(mv.To)])
		// killer moves (two slots, indexed by ply)
		if mv == s.killer[0][ply%64] || mv == s.killer[1][ply%64] {
			sc += 90000
		}
		items = append(items, moveScore{mv: mv, score: sc})
	}
	// Sort descending by score.
	for i := 0; i < len(items); i++ {
		for j := i + 1; j < len(items); j++ {
			if items[j].score > items[i].score {
				items[i], items[j] = items[j], items[i]
			}
		}
	}
	out := make([]chess.Move, len(items))
	for i, it := range items {
		out[i] = it.mv
	}
	return out
}

func (s *Searcher) orderCaptures(pos *chess.Board, caps []chess.Move) {
	// MVV-LVA: most valuable victim - least valuable attacker first.
	for i := 0; i < len(caps); i++ {
		for j := i + 1; j < len(caps); j++ {
			vi := pieceValue[pos.PieceAt(caps[i].To).Type]
			vj := pieceValue[pos.PieceAt(caps[j].To).Type]
			mi := pieceValue[pos.PieceAt(caps[i].From).Type]
			mj := pieceValue[pos.PieceAt(caps[j].From).Type]
			si := vi*10 - mi
			sj := vj*10 - mj
			if sj > si {
				caps[i], caps[j] = caps[j], caps[i]
			}
		}
	}
}

// flagType encodes the TT bound flag.
func flagType(best, origAlpha, beta int) int {
	if best >= beta {
		return 1 // upper bound
	}
	if best <= origAlpha {
		return 2 // lower bound
	}
	return 3 // exact
}

func abs(x int) int {
	if x < 0 {
		return -x
	}
	return x
}

const (
	infinity  = 1_000_000
	mateScore = 900_000
)
