package match

// TurnDeque is a two-player turn deque [White, Black]. Front() is the mover.
type TurnDeque struct {
	items [2]Color
	front int
}

// NewTurnDeque returns [White, Black] with White to move first.
func NewTurnDeque() *TurnDeque {
	return &TurnDeque{items: [2]Color{White, Black}, front: 0}
}

// Front returns the color whose turn it is.
func (d *TurnDeque) Front() Color { return d.items[d.front] }

// Rotate advances the turn to the opponent.
func (d *TurnDeque) Rotate() { d.front = (d.front + 1) % 2 }

// Size is always 2.
func (d *TurnDeque) Size() int { return 2 }
