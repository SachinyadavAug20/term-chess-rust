package chess

// MoveList is a fixed-capacity, allocation-free container for generated moves.
type MoveList struct {
	items [256]Move
	count int
}

// Clear resets the list for reuse.
func (ml *MoveList) Clear() { ml.count = 0 }

// Len returns the number of moves in the list.
func (ml *MoveList) Len() int { return ml.count }

// Append adds a move to the list. It panics if the list is full.
func (ml *MoveList) Append(m Move) {
	if ml.count >= len(ml.items) {
		panic("chess: MoveList full")
	}
	ml.items[ml.count] = m
	ml.count++
}

// Get returns the move at index i.
func (ml *MoveList) Get(i int) Move { return ml.items[i] }

// PseudoLegalMoves appends all pseudo-legal moves for the side to move on b
// into ml. It does not allocate and does not filter king safety (that is the
// responsibility of LegalMoves). The same *MoveList may be reused across
// calls.
func PseudoLegalMoves(b *Board, ml *MoveList) {
	ml.Clear()
	side := b.Side()
	for _, s := range AllSquares() {
		p := b.PieceAt(s)
		if p.Empty() || p.Color != side {
			continue
		}
		switch p.Type {
		case Pawn:
			genPawn(b, ml, s, p)
		case Knight:
			genSlidingOrJump(b, ml, s, KnightAttacks[s.index()], false)
		case Bishop:
			genSlider(b, ml, s, sliderRayDirs[Bishop])
		case Rook:
			genSlider(b, ml, s, sliderRayDirs[Rook])
		case Queen:
			genSlider(b, ml, s, sliderRayDirs[Queen])
		case King:
			genKing(b, ml, s, p)
		}
	}
}

func genPawn(b *Board, ml *MoveList, s Square, p Piece) {
	dir := p.Color.PawnDir()
	opp := p.Color.Opposite()
	promoRank := p.Color.PromotionRank()

	// Quiet pushes.
	one := s.Shift(0, dir)
	if one != NoSquare && b.PieceAt(one).Empty() {
		if one.Rank() == promoRank {
			for _, promo := range PromotionPieces {
				ml.Append(Move{From: s, To: one, Promotion: promo})
			}
		} else {
			ml.Append(Move{From: s, To: one})
			// Double step from the starting rank.
			if (p.Color == White && s.Rank() == 2) || (p.Color == Black && s.Rank() == 7) {
				two := one.Shift(0, dir)
				if two != NoSquare && b.PieceAt(two).Empty() {
					ml.Append(Move{From: s, To: two})
				}
			}
		}
	}
	// Captures (including en passant).
	for _, df := range []int{-1, 1} {
		cap := s.Shift(df, dir)
		if cap == NoSquare {
			continue
		}
		isEP := b.HasEnPassant() && cap == b.EnPassant()
		target := b.PieceAt(cap)
		if isEP || (target.Color == opp && !target.Empty()) {
			if cap.Rank() == promoRank {
				for _, promo := range PromotionPieces {
					ml.Append(Move{From: s, To: cap, Promotion: promo})
				}
			} else {
				ml.Append(Move{From: s, To: cap})
			}
		}
	}
}

func genSlider(b *Board, ml *MoveList, s Square, dirs []int) {
	for _, d := range dirs {
		for _, t := range Rays[d][s.index()] {
			target := b.PieceAt(t)
			if target.Empty() {
				ml.Append(Move{From: s, To: t})
				continue
			}
			if target.Color != b.Side() {
				ml.Append(Move{From: s, To: t})
			}
			break
		}
	}
}

func genSlidingOrJump(b *Board, ml *MoveList, s Square, targets []Square, _ bool) {
	for _, t := range targets {
		target := b.PieceAt(t)
		if target.Empty() || target.Color != b.Side() {
			ml.Append(Move{From: s, To: t})
		}
	}
}

func genKing(b *Board, ml *MoveList, s Square, p Piece) {
	for _, t := range KingAttacks[s.index()] {
		target := b.PieceAt(t)
		if target.Empty() || target.Color != b.Side() {
			ml.Append(Move{From: s, To: t})
		}
	}
	genCastling(b, ml, s, p)
}

func genCastling(b *Board, ml *MoveList, s Square, p Piece) {
	if p.Type != King {
		return
	}
	c := p.Color
	var kingHome, rookKS, rookQS Square
	var ks1, ks2 Square
	var q1, q2, q3 Square
	if c == White {
		kingHome, rookKS, rookQS = e1, h1, a1
		ks1, ks2 = f1, g1
		q1, q2, q3 = d1, c1, b1
	} else {
		kingHome, rookKS, rookQS = e8, h8, a8
		ks1, ks2 = f8, g8
		q1, q2, q3 = d8, c8, b8
	}
	if s != kingHome {
		return
	}
	home := Piece{Type: Rook, Color: c}
	// Kingside.
	if b.Castling().Has(c, true) && b.PieceAt(rookKS) == home &&
		b.PieceAt(ks1).Empty() && b.PieceAt(ks2).Empty() {
		ml.Append(Move{From: s, To: ks2})
	}
	// Queenside (path includes b1/b8).
	if b.Castling().Has(c, false) && b.PieceAt(rookQS) == home &&
		b.PieceAt(q1).Empty() && b.PieceAt(q2).Empty() && b.PieceAt(q3).Empty() {
		ml.Append(Move{From: s, To: q2})
	}
}
