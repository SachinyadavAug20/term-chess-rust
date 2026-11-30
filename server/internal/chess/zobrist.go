package chess

// Zobrist is a fixed-seed incremental hashing scheme for chess positions.
type Zobrist struct {
	pieceKeys  [64][7][2]uint64 // [square][pieceType][color]
	sideKey    uint64
	castleKeys [16]uint64
	epKeys     [8]uint64 // [file]
}

// NewZobrist returns a Zobrist keyed by a deterministic generator seeded with
// seed. The same seed always produces the same tables.
func NewZobrist(seed int64) *Zobrist {
	z := &Zobrist{}
	state := uint64(seed)
	if state == 0 {
		state = 0x9E3779B97F4A7C15
	}
	next := func() uint64 {
		state ^= state << 13
		state ^= state >> 7
		state ^= state << 17
		return state
	}
	for s := 0; s < 64; s++ {
		for t := 0; t < 7; t++ {
			for c := 0; c < 2; c++ {
				z.pieceKeys[s][t][c] = next()
			}
		}
	}
	z.sideKey = next()
	for i := range z.castleKeys {
		z.castleKeys[i] = next()
	}
	for i := range z.epKeys {
		z.epKeys[i] = next()
	}
	return z
}

// Hash returns the full Zobrist hash of b.
func (z *Zobrist) Hash(b *Board) uint64 {
	var h uint64
	for _, s := range AllSquares() {
		p := b.PieceAt(s)
		if p.Empty() {
			continue
		}
		h ^= z.pieceKeys[s.index()][p.Type][p.Color]
	}
	if b.side == Black {
		h ^= z.sideKey
	}
	h ^= z.castleKeys[b.castling]
	if b.enPassant != NoSquare {
		h ^= z.epKeys[b.enPassant.File()-1]
	}
	return h
}

// XorPiece toggles piece p at square s in the running hash.
func (z *Zobrist) XorPiece(hash uint64, s Square, p Piece) uint64 {
	return hash ^ z.pieceKeys[s.index()][p.Type][p.Color]
}

// XorSide toggles the side-to-move key in the running hash.
func (z *Zobrist) XorSide(hash uint64) uint64 {
	return hash ^ z.sideKey
}

// XorCastling replaces the castling contribution of old with new in the
// running hash.
func (z *Zobrist) XorCastling(hash uint64, old, new CastlingRights) uint64 {
	return hash ^ z.castleKeys[old] ^ z.castleKeys[new]
}

// XorEP toggles the en-passant file key for s (NoSquare is a no-op).
func (z *Zobrist) XorEP(hash uint64, s Square) uint64 {
	if s == NoSquare {
		return hash
	}
	return hash ^ z.epKeys[s.File()-1]
}

// UpdateMove advances the running hash by one pseudo-move: remove the moving
// piece from from, add it at to, remove a capture at to if any, flip the
// side, and swap in the new castling/ep contributions.
func (z *Zobrist) UpdateMove(hash uint64, from, to Square, moving, captured Piece,
	oldCR, newCR CastlingRights, oldEP, newEP Square) uint64 {
	hash = z.XorPiece(hash, from, moving)
	hash = z.XorPiece(hash, to, moving)
	if !captured.Empty() {
		hash = z.XorPiece(hash, to, captured)
	}
	hash = z.XorCastling(hash, oldCR, newCR)
	hash = z.XorEP(hash, oldEP)
	hash = z.XorEP(hash, newEP)
	hash = z.XorSide(hash)
	return hash
}
