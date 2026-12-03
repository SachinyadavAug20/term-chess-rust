package e2e

import (
	"net/http/httptest"
	"testing"
	"time"

	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/matchmaking"
	"github.com/termchess/chess/server/internal/store"
	"github.com/termchess/chess/server/internal/transport/ws"
	"go.uber.org/goleak"
)

func boolPtr(b bool) *bool { return &b }

// newE2EServer spins up an in-process chessd on a random port backed by a
// fresh t.TempDir() SQLite database and score-based matchmaking.
func newE2EServer(t *testing.T) (*httptest.Server, *ws.Server, *store.SQLiteStore, *match.GameManager) {
	t.Helper()
	dir := t.TempDir()
	st, err := store.Open(dir+"/chess.db", "e2e-test-secret")
	if err != nil {
		t.Fatalf("open store: %v", err)
	}
	mgr := match.New(matchmaking.ScoreBasedMatching{}, st, time.Now, nil)
	srv := ws.New("127.0.0.1:0", nil, nil, "dev", "abc", mgr, st, "e2e-test-secret")
	hs := httptest.NewServer(srv.Handler())
	return hs, srv, st, mgr
}

// stop shuts down the HTTP server, match manager and store, then asserts that
// no goroutines were leaked. It must be the last action of a test.
func stop(t *testing.T, hs *httptest.Server, srv *ws.Server, mgr *match.GameManager, st *store.SQLiteStore) {
	t.Helper()
	hs.Close()
	_ = mgr.Close()
	if st != nil {
		_ = st.Close()
	}
	// Give the DB connection pool, sweeper and listener accept goroutines a
	// moment to exit after Close() so the leak check is not flaky.
	time.Sleep(100 * time.Millisecond)
	// Abandonment timers are per-session and are cancelled when a session
	// closes, but if a client connection died abruptly (e.g. a read deadline
	// expired) the timer may outlive the session. Cancel them all so goleak
	// does not report a spurious leak.
	if srv != nil {
		srv.StopAllAbandonmentTimers()
	}
	goleak.VerifyNone(t)
}
