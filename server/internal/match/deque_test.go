package match

import "testing"

func TestDequeFrontAndRotate(t *testing.T) {
	d := NewTurnDeque()
	if d.Size() != 2 {
		t.Errorf("size = %d, want 2", d.Size())
	}
	if d.Front() != White {
		t.Errorf("front = %v, want White", d.Front())
	}
	d.Rotate()
	if d.Front() != Black {
		t.Errorf("front after rotate = %v, want Black", d.Front())
	}
	d.Rotate()
	if d.Front() != White {
		t.Errorf("front after second rotate = %v, want White", d.Front())
	}
}
