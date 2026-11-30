package match

// Clock is a Fischer clock with an injectable now (milliseconds).
type Clock struct {
	now       func() int64
	remaining [2]int64 // ms remaining per color
	increment int64
	updatedAt [2]int64 // now() when remaining[color] was last authoritatively set
	active    Color
	paused    bool
}

// NewClock returns a Fischer clock with initialMs per side and incrementMs
// added after each move.
func NewClock(now func() int64, initialMs, incrementMs int64) *Clock {
	t := now()
	return &Clock{
		now:       now,
		remaining: [2]int64{initialMs, initialMs},
		increment: incrementMs,
		updatedAt: [2]int64{t, t},
		active:    White,
	}
}

// TimeLeft returns the remaining milliseconds for color, draining the active
// clock up to now.
func (c *Clock) TimeLeft(color Color) int64 {
	if c.paused {
		return c.remaining[color]
	}
	if c.active == color {
		return c.remaining[color] - (c.now() - c.updatedAt[color])
	}
	return c.remaining[color]
}

// IsTimeout reports whether color's clock is at or below zero.
func (c *Clock) IsTimeout(color Color) bool { return c.TimeLeft(color) <= 0 }

// Consume deducts ms from color's clock (their move just finished).
func (c *Clock) Consume(color Color, ms int64) {
	c.remaining[color] -= c.elapsed(color)
	c.updatedAt[color] = c.now()
	c.remaining[color] -= ms
}

// Switch adds the increment to the player who just moved (the active color),
// then switches the active clock to the opponent.
func (c *Clock) Switch() {
	c.remaining[c.active] -= c.elapsed(c.active)
	c.updatedAt[c.active] = c.now()
	c.remaining[c.active] += c.increment
	c.active = c.active.Opposite()
	c.updatedAt[c.active] = c.now()
}

// Pause stops the active clock from draining.
func (c *Clock) Pause() {
	c.remaining[c.active] -= c.elapsed(c.active)
	c.updatedAt[c.active] = c.now()
	c.paused = true
}

// Resume restarts the active clock from now.
func (c *Clock) Resume() {
	c.paused = false
	c.updatedAt[c.active] = c.now()
}

func (c *Clock) elapsed(color Color) int64 {
	if c.paused || c.active != color {
		return 0
	}
	return c.now() - c.updatedAt[color]
}
