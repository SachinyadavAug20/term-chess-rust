package server

import (
	"context"
	"errors"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/termchess/chess/server/internal/config"
	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/store"
	"github.com/termchess/chess/server/internal/transport/ws"
)

// Server wraps an HTTP server with graceful shutdown support, wired to the
// game manager, SQLite store, and WebSocket transport.
type Server struct {
	httpServer *http.Server
	logger     *slog.Logger
	cfg        *config.Config
	wsServer   *ws.Server
	manager    *match.GameManager
	store      store.Store
}

// New creates a Server from config and logger, wiring the game manager,
// SQLite store, and WebSocket transport.
func New(cfg *config.Config, logger *slog.Logger, manager *match.GameManager, s store.Store) *Server {
	mux := http.NewServeMux()
	mux.HandleFunc("/healthz", healthHandler)
	mux.HandleFunc("/version", versionHandler)

	wss := ws.New(cfg.Addr, logger, nil, "0.1.0", "", manager, s, cfg.AuthSecret)
	mux.HandleFunc("/ws", wss.HandleWS)

	srv := &http.Server{
		Addr:              cfg.Addr,
		Handler:           mux,
		ReadHeaderTimeout: 5 * time.Second,
		ReadTimeout:       10 * time.Second,
		WriteTimeout:      10 * time.Second,
		IdleTimeout:       120 * time.Second,
	}

	return &Server{
		httpServer: srv,
		logger:     logger,
		cfg:        cfg,
		wsServer:   wss,
		manager:    manager,
		store:      s,
	}
}

// Manager returns the game manager for testing and composition.
func (s *Server) Manager() *match.GameManager { return s.manager }

// Store returns the persistence store.
func (s *Server) Store() store.Store { return s.store }

// WSServer returns the WebSocket server for testing.
func (s *Server) WSServer() *ws.Server { return s.wsServer }

// healthHandler returns 200 OK with a JSON body.
func healthHandler(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write([]byte(`{"status":"ok"}`))
}

// versionHandler returns the server version.
func versionHandler(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write([]byte(`{"version":"0.1.0"}`))
}

// ListenAndServe starts the HTTP server and blocks until shutdown.
func (s *Server) ListenAndServe() error {
	s.logger.Info("starting chessd", "addr", s.cfg.Addr)

	quit := make(chan os.Signal, 1)
	signal.Notify(quit, syscall.SIGINT, syscall.SIGTERM)

	go func() {
		if err := s.httpServer.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
			s.logger.Error("server failed", "err", err)
			os.Exit(1)
		}
	}()

	<-quit
	s.logger.Info("shutting down chessd")

	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()

	if err := s.httpServer.Shutdown(ctx); err != nil {
		s.logger.Error("server shutdown failed", "err", err)
		return err
	}
	s.wsServer.Stop()
	s.manager.Shutdown(ctx)
	s.logger.Info("server stopped")
	return nil
}

// wsMetrics returns a placeholder metrics handler for the /metrics route.
func wsMetrics() http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/plain; version=0.0.4")
		w.WriteHeader(http.StatusOK)
		_, _ = w.Write([]byte("# HELP uptime_seconds Server uptime in seconds.\n# TYPE uptime_seconds gauge\n"))
	})
}
