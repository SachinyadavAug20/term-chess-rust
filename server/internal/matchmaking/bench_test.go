package matchmaking

import (
	"math/rand"
	"testing"
	"time"
)

func BenchmarkFindMatch1000(b *testing.B) {
	now := time.Now()
	makePool := func() []Ticket {
		pool := make([]Ticket, 1000)
		for i := range pool {
			pool[i] = Ticket{
				UserID:      string(rune('a'+i%26)) + string(rune('0'+(i/26)%10)),
				Rating:      1000 + rand.Intn(2000),
				Rated:       i%2 == 0,
				TimeControl: TimeControl{60000, 0},
				EnqueuedAt:  now.Add(-time.Duration(i) * time.Millisecond),
			}
		}
		return pool
	}
	pool := makePool()
	s := ScoreBasedMatching{}
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		_, _, _ = s.FindMatch(pool)
	}
}
