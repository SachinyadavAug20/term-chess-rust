package chess

// GameStatus is the result of Game.Status().
type GameStatus int

const (
	Check GameStatus = iota
	Checkmate
	Stalemate
	DrawFiftyMove
	DrawThreefold
	DrawInsufficientMaterial
	InProgress
)

func (gs GameStatus) String() string {
	switch gs {
	case Check:
		return "check"
	case Checkmate:
		return "checkmate"
	case Stalemate:
		return "stalemate"
	case DrawFiftyMove:
		return "draw-fifty-move"
	case DrawThreefold:
		return "draw-threefold"
	case DrawInsufficientMaterial:
		return "draw-insufficient-material"
	default:
		return "in-progress"
	}
}

// IsDraw reports whether gs is a terminal draw.
func (gs GameStatus) IsDraw() bool {
	return gs == DrawFiftyMove || gs == DrawThreefold || gs == DrawInsufficientMaterial
}

// IsTerminal reports whether the game is over.
func (gs GameStatus) IsTerminal() bool {
	return gs == Checkmate || gs.IsDraw()
}
