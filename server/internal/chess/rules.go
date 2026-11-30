package chess

// cornerRight maps a corner square to the color and side whose castling right
// it represents (the owner of the rook that starts there).
func cornerRight(sq Square) (Color, bool, bool) {
	switch sq {
	case a1:
		return White, false, true
	case h1:
		return White, true, true
	case a8:
		return Black, false, true
	case h8:
		return Black, true, true
	}
	return White, false, false
}

// applyMove mutates b by applying pseudo-move m (assumed pseudo-legal). It
// updates castling rights, en-passant, the half/fullmove clocks and the side
// to move. It does not check king safety.
func (b *Board) applyMove(m Move) {
	if m.From == NoSquare {
		return
	}
	moved := b.PieceAt(m.From)
	captured := b.PieceAt(m.To)
	isEP := m.IsEP(b)

	pieceToPlace := moved
	if m.Promotion != None {
		pieceToPlace = Piece{Type: m.Promotion, Color: moved.Color}
	}

	b.Remove(m.From)
	b.Place(m.To, pieceToPlace)

	// Castling: move the rook.
	if m.IsCastle() && moved.IsKing() {
		rankBase := (m.To.Rank() - 1) * 8
		var fromRook, toRook Square
		if m.To.File() == 7 { // kingside: king e->g, rook h->f
			fromRook, toRook = Square(rankBase+7), Square(rankBase+5)
		} else { // queenside: king e->c, rook a->d
			fromRook, toRook = Square(rankBase+0), Square(rankBase+3)
		}
		rook := b.PieceAt(fromRook)
		b.Remove(fromRook)
		b.Place(toRook, rook)
	}

	// En-passant capture: remove the pawn behind the destination.
	if isEP {
		captured = b.PieceAt(Square((m.From.Rank()-1)*8 + (m.To.File() - 1)))
		b.Remove(Square((m.From.Rank()-1)*8 + (m.To.File() - 1)))
	}

	// Castling rights after the move.
	b.castling = b.castlingAfterMove(m, moved, captured)

	// Halfmove clock: reset on pawn move or capture.
	halfmove := b.halfmove + 1
	if moved.IsPawn() || !captured.Empty() || isEP {
		halfmove = 0
	}
	// Fullmove increments after Black's move.
	fullmove := b.fullmove
	if b.side == Black {
		fullmove++
	}

	// En-passant: only after a double pawn push.
	b.enPassant = NoSquare
	if moved.IsPawn() && m.From.Distance(m.To) == 2 {
		midRank := (m.From.Rank() + m.To.Rank()) / 2
		b.enPassant = Square((midRank-1)*8 + (m.From.File() - 1))
	}

	b.side = b.side.Opposite()
	b.halfmove = halfmove
	b.fullmove = fullmove
}

// castlingAfterMove returns the castling rights after moving `moved` and
// capturing `captured`.
func (b *Board) castlingAfterMove(m Move, moved, captured Piece) CastlingRights {
	cr := b.castling
	if moved.Type == King {
		cr = cr.Clear(moved.Color, true).Clear(moved.Color, false)
	}
	clearIfRookAt := func(sq Square, p Piece) {
		if p.Type != Rook {
			return
		}
		c, ks, ok := cornerRight(sq)
		if ok {
			cr = cr.Clear(c, ks)
		}
	}
	clearIfRookAt(m.From, moved)  // rook leaves its home corner
	clearIfRookAt(m.To, captured) // rook captured on its home corner
	return cr
}

// MakeMove clones b, applies pseudo-move m to the clone, and returns it.
func (b *Board) MakeMove(m Move) (*Board, error) {
	if m.From == NoSquare && m.To == NoSquare {
		nb := b.Clone()
		nb.side = nb.side.Opposite()
		return nb, nil
	}
	if m.From == NoSquare || m.To == NoSquare ||
		m.From < a1 || m.From > h8 || m.To < a1 || m.To > h8 {
		return nil, ErrIllegalMove
	}
	p := b.PieceAt(m.From)
	if p.Empty() {
		return nil, ErrIllegalMove
	}
	nb := b.Clone()
	nb.applyMove(m)
	return nb, nil
}

// LegalMoves returns the pseudo-legal moves that do not leave the side to
// move's king attacked. A nil/empty list means the side has no legal move.
func (b *Board) LegalMoves() []Move {
	side := b.Side()
	ks := b.KingSquare(side)
	ml := &MoveList{}
	PseudoLegalMoves(b, ml)
	var out []Move
	for i := 0; i < ml.Len(); i++ {
		m := ml.Get(i)
		moved := b.PieceAt(m.From)
		nb, err := b.MakeMove(m)
		if err != nil {
			continue
		}
		newKS := ks
		if m.From == ks {
			newKS = m.To
		}
		if !nb.IsAttacked(newKS, side.Opposite()) {
			// Castling: king must not start in check or pass through check.
			if m.IsCastle() && moved.Type == King {
				if b.IsAttacked(ks, side.Opposite()) {
					continue
				}
				var pathSq Square
				if m.To.File() == 7 { // kingside: king e->g, pass through f (index 5)
					pathSq = Square((ks.Rank()-1)*8 + 5)
				} else { // queenside: king e->c, pass through d (index 3)
					pathSq = Square((ks.Rank()-1)*8 + 3)
				}
				if b.IsAttacked(pathSq, side.Opposite()) {
					continue
				}
			}
			out = append(out, m)
		}
	}
	return out
}

// insufficientMaterial reports whether the position cannot end in checkmate by
// either side (insufficient mating material).
func insufficientMaterial(b *Board) bool {
	wMinor := 0
	bMinor := 0
	total := 0
	for _, s := range AllSquares() {
		p := b.PieceAt(s)
		if p.Empty() || p.Type == King {
			continue
		}
		total++
		if p.Color == White {
			wMinor++
		} else {
			bMinor++
		}
		if p.Type == Pawn || p.Type == Rook || p.Type == Queen {
			return false
		}
	}
	if total == 0 {
		return true
	}
	if total == 1 {
		return true
	}
	if total == 2 && wMinor == 1 && bMinor == 1 {
		// king + knight vs king + knight (or bishop+knight is sufficient).
		return true
	}
	return false
}
