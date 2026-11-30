package chess

import "errors"

// ErrIllegalMove is returned when a move is not legal in the current position.
var ErrIllegalMove = errors.New("illegal move")

// ErrGameOver is returned when a move is applied to a finished game.
var ErrGameOver = errors.New("game over")

// ErrBadUCI is declared in move.go.
