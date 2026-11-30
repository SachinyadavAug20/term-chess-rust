package observability

import (
	"fmt"
	"net/http"
	"sync"
	"time"
)

// Metrics holds the Prometheus-style gauges exposed on /metrics.
type Metrics struct {
	mu            sync.Mutex
	startTime     time.Time
	wsConnections int
}

// NewMetrics returns a Metrics clock started at now.
func NewMetrics() *Metrics {
	return &Metrics{startTime: time.Now()}
}

// UptimeSeconds returns elapsed seconds since the server started.
func (m *Metrics) UptimeSeconds() float64 {
	return time.Since(m.startTime).Seconds()
}

// WSConnections returns the current WebSocket connection count.
func (m *Metrics) WSConnections() int {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.wsConnections
}

// IncWS increments the WebSocket connection count.
func (m *Metrics) IncWS() {
	m.mu.Lock()
	m.wsConnections++
	m.mu.Unlock()
}

// DecWS decrements the WebSocket connection count.
func (m *Metrics) DecWS() {
	m.mu.Lock()
	if m.wsConnections > 0 {
		m.wsConnections--
	}
	m.mu.Unlock()
}

// Handler returns an HTTP handler exposing metrics in Prometheus text format.
func (m *Metrics) Handler() http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", `text/plain; version=0.0.4; charset=utf-8`)
		fmt.Fprintf(w, "# HELP chess_uptime_seconds Server uptime in seconds.\n")
		fmt.Fprintf(w, "# TYPE chess_uptime_seconds gauge\n")
		fmt.Fprintf(w, "chess_uptime_seconds %f\n", m.UptimeSeconds())
		fmt.Fprintf(w, "# HELP chess_ws_connections Current WebSocket connections.\n")
		fmt.Fprintf(w, "# TYPE chess_ws_connections gauge\n")
		fmt.Fprintf(w, "chess_ws_connections %d\n", m.WSConnections())
	})
}
