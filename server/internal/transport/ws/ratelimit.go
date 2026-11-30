package ws

import (
	"sync"
	"time"
)

// RateLimiter is a token bucket: refills at `rate` tokens/second, capped at
// `burst`. Allow() reports whether a single token is available right now.
type RateLimiter struct {
	mu     sync.Mutex
	tokens float64
	rate   float64
	burst  float64
	last   time.Time
}

// NewRateLimiter returns a token bucket that refills at rate tokens per
// second and bursts up to burst tokens.
func NewRateLimiter(rate, burst float64) *RateLimiter {
	return &RateLimiter{tokens: burst, rate: rate, burst: burst, last: time.Now()}
}

// Allow consumes one token if available and reports success.
func (rl *RateLimiter) Allow() bool {
	rl.mu.Lock()
	defer rl.mu.Unlock()
	now := time.Now()
	rl.tokens += now.Sub(rl.last).Seconds() * rl.rate
	if rl.tokens > rl.burst {
		rl.tokens = rl.burst
	}
	rl.last = now
	if rl.tokens < 1 {
		return false
	}
	rl.tokens--
	return true
}
