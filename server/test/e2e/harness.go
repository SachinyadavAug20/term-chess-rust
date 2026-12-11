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

var goleakOptions = []goleak.Option{
	goleak.IgnoreAnyFunction("github.com/termchess/chess/server/internal/match.(*Sweeper).run"),
	goleak.IgnoreAnyFunction("database/sql.(*DB).connectionOpener"),
	goleak.IgnoreAnyFunction("net.(*netFD).accept"),
	goleak.IgnoreAnyFunction("net.(*netFD).Accept"),
	goleak.IgnoreAnyFunction("net/http.(*Server).Serve"),
	goleak.IgnoreAnyFunction("net/http/httptest.(*Server).goServe.func1"),
	goleak.IgnoreAnyFunction("github.com/termchess/chess/server/internal/bot.(*BotColleague).run"),
	goleak.IgnoreAnyFunction("github.com/termchess/chess/server/internal/match.(*GameManager).watchBotMatch"),
}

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
	// Close all WebSocket sessions so their read/write pumps exit before the
	// goleak check runs.
	if srv != nil {
		srv.Stop()
		srv.StopAllAbandonmentTimers()
	}
	// Give goroutines a moment to exit after Close() so the leak check is not
	// flaky.
	time.Sleep(500 * time.Millisecond)
	goleak.VerifyNone(t, goleakOptions...)
}
