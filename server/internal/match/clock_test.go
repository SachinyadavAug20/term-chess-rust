package match

import "testing"

func nowFaker(t *testing.T) *int64 {
	v := int64(0)
	return &v
}

func TestClockTimeLeftDrains(t *testing.T) {
	now := nowFaker(t)
	c := NewClock(func() int64 { return *now }, 60000, 0)
	if c.TimeLeft(White) != 60000 {
		t.Errorf("initial = %d, want 60000", c.TimeLeft(White))
	}
	*now += 10000
	if c.TimeLeft(White) != 50000 {
		t.Errorf("after drain = %d, want 50000", c.TimeLeft(White))
	}
	if c.TimeLeft(Black) != 60000 {
		t.Errorf("black not draining = %d", c.TimeLeft(Black))
	}
}

func TestClockIncrementOnSwitch(t *testing.T) {
	now := nowFaker(t)
	c := NewClock(func() int64 { return *now }, 60000, 1000)
	// White moves and consumes 5000ms.
	c.Consume(White, 5000)
	if c.TimeLeft(White) != 55000 {
		t.Errorf("white after consume = %d, want 55000", c.TimeLeft(White))
	}
	c.Switch() // white gets +increment, black becomes active
	if c.TimeLeft(White) != 56000 {
		t.Errorf("white after switch increment = %d, want 56000", c.TimeLeft(White))
	}
	if c.active != Black {
		t.Errorf("active = %v, want Black", c.active)
	}
}

func TestClockTimeoutAtZero(t *testing.T) {
	now := nowFaker(t)
	c := NewClock(func() int64 { return *now }, 1000, 0)
	*now += 1000
	if !c.IsTimeout(White) {
		t.Errorf("white should be timeout at exactly 0")
	}
	if c.IsTimeout(Black) {
		t.Errorf("black should not timeout")
	}
}

func TestClockPauseResume(t *testing.T) {
	now := nowFaker(t)
	c := NewClock(func() int64 { return *now }, 60000, 0)
	c.Pause()
	*now += 100000
	if c.TimeLeft(White) != 60000 {
		t.Errorf("paused time should not drain = %d", c.TimeLeft(White))
	}
	c.Resume()
	*now += 5000
	if c.TimeLeft(White) != 55000 {
		t.Errorf("after resume drain = %d, want 55000", c.TimeLeft(White))
	}
}
