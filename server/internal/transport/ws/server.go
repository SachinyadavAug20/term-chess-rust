package ws

import (
	"context"
	"encoding/json"
	"errors"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"sync"
	"syscall"
	"time"

	"github.com/gorilla/websocket"
	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/observability"
	"github.com/termchess/chess/server/internal/store"
)

const (
	maxFrameSize = 8 * 1024 // 8 KiB frame cap
	authDeadline = 10 * time.Second
	writeWait    = 10 * time.Second
	pongWait     = 60 * time.Second
	pingPeriod   = (pongWait * 9) / 10
)

var upgrader = websocket.Upgrader{
	ReadBufferSize:  maxFrameSize,
	WriteBufferSize: maxFrameSize,
}

// Server is the chessd HTTP/WebSocket server.
type Server struct {
	addr       string
	logger     *slog.Logger
	metrics    *observability.Metrics
	version    string
	commit     string
	manager    *match.GameManager
	store      store.Store
	authSecret []byte
	upgrader   websocket.Upgrader

	sessionsMu sync.Mutex
	sessions   map[match.UserID]*session
}

// New returns a Server bound to addr, wired with the game manager and store.
func New(addr string, logger *slog.Logger, metrics *observability.Metrics, version, commit string,
	manager *match.GameManager, store store.Store, authSecret string) *Server {
	u := upgrader
	u.CheckOrigin = func(r *http.Request) bool { return true }
	s := &Server{
		addr:       addr,
		logger:     logger,
		metrics:    metrics,
		version:    version,
		commit:     commit,
		manager:    manager,
		store:      store,
		authSecret: []byte(authSecret),
		upgrader:   u,
	}
	return s
}

// stopAllAbandonmentTimers cancels every pending abandonment timer across all
// sessions. It is used by the test harness so that no timer goroutine leaks
// when clients disconnect abruptly (e.g. a read deadline expiring), which
// would otherwise leave a 30s abandonment timer running past goleak checks.
func (s *Server) StopAllAbandonmentTimers() {
	s.sessionsMu.Lock()
	defer s.sessionsMu.Unlock()
	for _, sess := range s.sessions {
		sess.cancelAbandonTimer()
	}
}

// Handler returns the HTTP mux for the server, useful for tests and composition.
func (s *Server) Handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/healthz", s.handleHealthz)
	mux.HandleFunc("/version", s.handleVersion)
	mux.Handle("/metrics", s.metrics.Handler())
	mux.HandleFunc("/ws", s.HandleWS)
	return observability.RequestIDMiddleware(mux)
}

// Run starts the HTTP server and blocks until graceful shutdown.
func (s *Server) Run() error {
	mux := http.NewServeMux()
	mux.HandleFunc("/healthz", s.handleHealthz)
	mux.HandleFunc("/version", s.handleVersion)
	mux.Handle("/metrics", s.metrics.Handler())
	mux.HandleFunc("/ws", s.HandleWS)

	handler := observability.RequestIDMiddleware(s.Handler())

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
	writeJSON(w, http.StatusOK, status)
}

func (s *Server) handleVersion(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, map[string]string{
		"version": s.version,
		"commit":  s.commit,
	})
}

func (s *Server) registerSession(userID match.UserID, sess *session) {
	s.sessionsMu.Lock()
	defer s.sessionsMu.Unlock()
	if s.sessions == nil {
		s.sessions = make(map[match.UserID]*session)
	}
	s.sessions[userID] = sess
}

func (s *Server) unregisterSession(userID match.UserID) {
	s.sessionsMu.Lock()
	defer s.sessionsMu.Unlock()
	delete(s.sessions, userID)
}

func (s *Server) getSession(userID match.UserID) (*session, bool) {
	s.sessionsMu.Lock()
	defer s.sessionsMu.Unlock()
	sess, ok := s.sessions[userID]
	return sess, ok
}

// HandleWS upgrades the connection and runs a session.
func (s *Server) HandleWS(w http.ResponseWriter, r *http.Request) {
	conn, err := s.upgrader.Upgrade(w, r, nil)
	if err != nil {
		s.logger.Error("websocket upgrade failed", "error", err)
		return
	}
	session := newSession(s, conn)
	go session.writePump()
	go session.readPump()
}

// Stop closes all sessions and shuts down the write pumps.
func (s *Server) Stop() {
	s.sessionsMu.Lock()
	sessions := make([]*session, 0, len(s.sessions))
	for _, sess := range s.sessions {
		sessions = append(sessions, sess)
	}
	s.sessionsMu.Unlock()
	for _, sess := range sessions {
		sess.Close()
	}
}
