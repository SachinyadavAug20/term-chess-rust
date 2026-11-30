package chess

import (
	"strconv"
	"strings"
)

// FENError is returned when a FEN string is malformed or describes an
// unreachable/illegal position.
type FENError struct {
	msg string
}

// NewFENError constructs a *FENError.
func NewFENError(msg string) *FENError { return &FENError{msg: msg} }

func (e *FENError) Error() string { return "fen: " + e.msg }

// ParseFEN parses a six-field FEN string into a Board. On failure the board
// is nil and the error is a *FENError; ParseFEN never panics on bad input.
func ParseFEN(s string) (*Board, error) {
	fields := strings.Fields(s)
	if len(fields) != 6 {
		return nil, NewFENError("expected 6 fields, got " + strconv.Itoa(len(fields)))
	}
	b := EmptyBoard()

	// Field 1: piece placement.
	if err := parsePlacement(b, fields[0]); err != nil {
		return nil, err
	}

	// Field 2: side to move.
	switch fields[1] {
	case "w":
		b.side = White
	case "b":
		b.side = Black
	default:
		return nil, NewFENError("invalid side to move " + fields[1])
	}

	// Field 3: castling.
	cr, err := parseCastling(fields[2])
	if err != nil {
		return nil, err
	}
	b.castling = cr

	// Field 4: en passant.
	if fields[3] != "-" {
		ep, err := ParseSquare(fields[3])
		if err != nil {
			return nil, NewFENError("invalid en-passant square " + fields[3])
		}
		if ep.Rank() != 3 && ep.Rank() != 6 {
			return nil, NewFENError("en-passant square not on rank 3/6: " + fields[3])
		}
		b.enPassant = ep
	}

	// Field 5: halfmove clock.
	hm, err := strconv.Atoi(fields[4])
	if err != nil || hm < 0 {
		return nil, NewFENError("invalid halfmove clock " + fields[4])
	}
	b.halfmove = hm

	// Field 6: fullmove number.
	fm, err := strconv.Atoi(fields[5])
	if err != nil || fm < 1 {
		return nil, NewFENError("invalid fullmove number " + fields[5])
	}
	b.fullmove = fm

	// Validate legality of the resulting position.
	if err := validate(b); err != nil {
		return nil, err
	}
	return b, nil
}

func parsePlacement(b *Board, placement string) error {
	ranks := strings.Split(placement, "/")
	if len(ranks) != 8 {
		return NewFENError("expected 8 ranks, got " + strconv.Itoa(len(ranks)))
	}
	kingCount := [2]int{}
	pawnCount := [2]int{}
	total := [2]int{}
	// ranks[0] is rank 8.
	for r := 0; r < 8; r++ {
		rankStr := ranks[7-r] // convert to rank 1..8
		sqBase := Square(r * 8)
		file := 0
		for i := 0; i < len(rankStr); i++ {
			ch := rankStr[i]
			if ch >= '1' && ch <= '8' {
				empties := int(ch - '0')
				file += empties
				if file > 8 {
					return NewFENError("rank " + strconv.Itoa(r+1) + " exceeds 8 files")
				}
				continue
			}
			piece, ok := fenCharToPiece(ch)
			if !ok {
				return NewFENError("invalid piece character " + string(ch))
			}
			if file >= 8 {
				return NewFENError("rank " + strconv.Itoa(r+1) + " exceeds 8 files")
			}
			sq := sqBase + Square(file)
			b.Set(sq, piece)
			file++
			if !piece.Empty() {
				total[piece.Color]++
				if piece.Type == King {
					kingCount[piece.Color]++
					b.kingSq[piece.Color] = sq
				}
				if piece.Type == Pawn {
					pawnCount[piece.Color]++
					if (piece.Color == White && sq.Rank() == 8) ||
						(piece.Color == Black && sq.Rank() == 1) {
						return NewFENError("pawn on first/last rank at " + sq.String())
					}
				}
			}
		}
		if file != 8 {
			return NewFENError("rank " + strconv.Itoa(r+1) + " has " + strconv.Itoa(file) + " files, expected 8")
		}
	}
	for c := 0; c < 2; c++ {
		if kingCount[c] > 1 {
			return NewFENError("duplicate king for color " + Color(c).String())
		}
		if pawnCount[c] > 8 || total[c] > 16 {
			return NewFENError("too many pieces for color " + Color(c).String())
		}
	}
	b.recomputeOccupied()
	return nil
}

func fenCharToPiece(ch byte) (Piece, bool) {
	switch ch {
	case 'P':
		return Piece{Type: Pawn, Color: White}, true
	case 'N':
		return Piece{Type: Knight, Color: White}, true
	case 'B':
		return Piece{Type: Bishop, Color: White}, true
	case 'R':
		return Piece{Type: Rook, Color: White}, true
	case 'Q':
		return Piece{Type: Queen, Color: White}, true
	case 'K':
		return Piece{Type: King, Color: White}, true
	case 'p':
		return Piece{Type: Pawn, Color: Black}, true
	case 'n':
		return Piece{Type: Knight, Color: Black}, true
	case 'b':
		return Piece{Type: Bishop, Color: Black}, true
	case 'r':
		return Piece{Type: Rook, Color: Black}, true
	case 'q':
		return Piece{Type: Queen, Color: Black}, true
	case 'k':
		return Piece{Type: King, Color: Black}, true
	default:
		return Piece{}, false
	}
}

// validate checks position invariants: side-not-to-move not in check.
func validate(b *Board) error {
	opp := b.side.Opposite()
	ks := b.kingSq[opp]
	if ks != NoSquare && b.IsAttacked(ks, b.side) {
		return NewFENError("side not to move is in check")
	}
	return nil
}

// recomputeOccupied rebuilds the occupied bitboard from squares.
func (b *Board) recomputeOccupied() {
	var m uint64
	for _, s := range AllSquares() {
		if !b.PieceAt(s).Empty() {
			m |= 1 << (s.index() & 63)
		}
	}
	b.occupied = m
}

// FEN returns the six-field FEN string for b.
func (b *Board) FEN() string {
	var sb strings.Builder
	for r := 7; r >= 0; r-- {
		empty := 0
		for f := 0; f < 8; f++ {
			s := Square(r*8 + f)
			p := b.PieceAt(s)
			if p.Empty() {
				empty++
			} else {
				if empty > 0 {
					sb.WriteByte(byte('0' + empty))
					empty = 0
				}
				sb.WriteByte(p.FENChar())
			}
		}
		if empty > 0 {
			sb.WriteByte(byte('0' + empty))
		}
		if r > 0 {
			sb.WriteByte('/')
		}
	}
	sb.WriteByte(' ')
	if b.side == White {
		sb.WriteByte('w')
	} else {
		sb.WriteByte('b')
	}
	sb.WriteByte(' ')
	sb.WriteString(b.castling.String())
	sb.WriteByte(' ')
	if b.enPassant == NoSquare {
		sb.WriteByte('-')
	} else {
		sb.WriteString(b.enPassant.String())
	}
	sb.WriteByte(' ')
	sb.WriteString(strconv.Itoa(b.halfmove) + " " + strconv.Itoa(b.fullmove))
	return sb.String()
}
