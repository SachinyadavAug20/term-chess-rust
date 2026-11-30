package ws

import (
	"context"
	"encoding/json"
	"errors"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/termchess/chess/server/internal/observability"
)

// dbPing checks database connectivity. Stubbed to ok until TICKET-08 provides
// a real store; the failure path is implemented below.
func dbPing() error {
	return nil
}

// Server is the chessd HTTP server.
type Server struct {
	addr    string
	logger  *slog.Logger
	metrics *observability.Metrics
	version string
	commit  string
}

// New returns a Server bound to addr.
func New(addr string, logger *slog.Logger, metrics *observability.Metrics, version, commit string) *Server {
	return &Server{addr: addr, logger: logger, metrics: metrics, version: version, commit: commit}
}

// Run starts the HTTP server and blocks until graceful shutdown.
func (s *Server) Run() error {
	mux := http.NewServeMux()
	mux.HandleFunc("/healthz", s.handleHealthz)
	mux.HandleFunc("/version", s.handleVersion)
	mux.Handle("/metrics", s.metrics.Handler())
	mux.HandleFunc("/ws", s.handleWS)

	handler := observability.RequestIDMiddleware(mux)

	srv := &http.Server{Addr: s.addr, Handler: handler}

	stop := make(chan os.Signal, 1)
	signal.Notify(stop, syscall.SIGINT, syscall.SIGTERM)

	go func() {
		s.logger.Info("starting chessd", "addr", s.addr)
		if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
			s.logger.Error("server stopped", "error", err)
		}
	}()

	<-stop
	s.logger.Info("shutting down", "drain", "10s")

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()

	second := make(chan os.Signal, 1)
	signal.Notify(second, syscall.SIGINT, syscall.SIGTERM)
	go func() {
		<-second
		s.logger.Error("second signal received, forcing exit")
		cancel()
		os.Exit(1)
	}()

	if err := srv.Shutdown(ctx); err != nil {
		s.logger.Error("shutdown error", "error", err)
	}
	s.logger.Info("server stopped")
	return nil
}

func writeJSON(w http.ResponseWriter, code int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(code)
	_ = json.NewEncoder(w).Encode(v)
}

func (s *Server) handleHealthz(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodGet {
		http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
		return
	}
	status := map[string]any{
		"status":   "ok",
		"version":  s.version,
		"db":       "ok",
		"uptime_s": s.metrics.UptimeSeconds(),
	}
	if err := dbPing(); err != nil {
		s.logger.Error("db ping failed", "error", err)
		status["status"] = "error"
		status["db"] = "error"
		writeJSON(w, http.StatusServiceUnavailable, status)
		return
	}
	writeJSON(w, http.StatusOK, status)
}

func (s *Server) handleVersion(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, map[string]string{
		"version": s.version,
		"commit":  s.commit,
	})
}

func (s *Server) handleWS(w http.ResponseWriter, r *http.Request) {
	http.Error(w, "websocket not yet implemented", http.StatusNotImplemented)
}
