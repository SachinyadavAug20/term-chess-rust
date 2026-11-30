package store

import (
	"database/sql"
	"os"
	"path/filepath"
	"sync"
	"testing"
	"time"
)

func newTestStore(t *testing.T) *SQLiteStore {
	t.Helper()
	dir := t.TempDir()
	path := filepath.Join(dir, "chess.db")
	s, err := Open(path, "test-secret-0123456789")
	if err != nil {
		t.Fatalf("open: %v", err)
	}
	t.Cleanup(func() { _ = s.Close() })
	return s
}

func TestCreateOrGetUser(t *testing.T) {
	s := newTestStore(t)
	id1, created, err := s.CreateOrGetUser("alice")
	if err != nil {
		t.Fatalf("create alice: %v", err)
	}
	if !created {
		t.Errorf("first creation should report created=true")
	}
	id2, created, err := s.CreateOrGetUser("alice")
	if err != nil {
		t.Fatalf("get alice: %v", err)
	}
	if created {
		t.Errorf("second lookup should report created=false")
	}
	if id1 != id2 {
		t.Errorf("same username should return same id: %q vs %q", id1, id2)
	}
	if _, _, err := s.CreateOrGetUser(""); err == nil {
		t.Errorf("empty username should error")
	}
}

func TestCreateOrGetUserRaceSafe(t *testing.T) {
	s := newTestStore(t)
	const workers = 50
	var wg sync.WaitGroup
	ids := make(chan string, workers)
	errs := make(chan error, workers)
	for i := 0; i < workers; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			id, _, err := s.CreateOrGetUser("bob")
			if err != nil {
				errs <- err
				return
			}
			ids <- id
		}()
	}
	wg.Wait()
	close(ids)
	close(errs)
	idSet := make(map[string]int)
	var errCount int
	for id := range ids {
		idSet[id]++
	}
	for err := range errs {
		if err != nil {
			errCount++
		}
	}
	if errCount != 0 {
		t.Errorf("expected no errors, got %d", errCount)
	}
	if len(idSet) != 1 {
		t.Errorf("expected exactly one id, got %d distinct: %v", len(idSet), idSet)
	}
	for id, n := range idSet {
		if n != workers {
			t.Errorf("id %q returned %d times, want %d", id, n, workers)
		}
	}
}

func TestPasswordHashing(t *testing.T) {
	s := newTestStore(t)
	id, created, err := s.CreateOrGetUser("carol")
	if err != nil || !created {
		t.Fatalf("create carol: %v created=%v", err, created)
	}
	// Unknown user / no password: indistinguishable from bad password.
	ok, err := s.CheckPassword(id, "wrong")
	if err != nil {
		t.Fatalf("checkpassword before set: %v", err)
	}
	if ok {
		t.Errorf("no password set should not verify")
	}
	if err := s.SetPassword(id, "secret"); err != nil {
		t.Fatalf("set password: %v", err)
	}
	ok, err = s.CheckPassword(id, "secret")
	if err != nil {
		t.Fatalf("checkpassword: %v", err)
	}
	if !ok {
		t.Errorf("correct password should verify")
	}
	ok, err = s.CheckPassword(id, "wrong")
	if err != nil {
		t.Fatalf("checkpassword wrong: %v", err)
	}
	if ok {
		t.Errorf("wrong password should not verify")
	}
	// Unknown user indistinguishable from bad password.
	ok, err = s.CheckPassword("does-not-exist", "secret")
	if err != nil {
		t.Fatalf("checkpassword unknown: %v", err)
	}
	if ok {
		t.Errorf("unknown user should not verify")
	}
}

func TestSessionTokens(t *testing.T) {
	s := newTestStore(t)
	id, _, err := s.CreateOrGetUser("dave")
	if err != nil {
		t.Fatalf("create dave: %v", err)
	}
	token, exp, err := s.CreateSession(id)
	if err != nil {
		t.Fatalf("create session: %v", err)
	}
	if token == "" {
		t.Errorf("token must not be empty")
	}
	if exp.Before(time.Now().Add(29 * 24 * time.Hour)) {
		t.Errorf("expiry should be ~30 days: %v", exp)
	}
	user, err := s.ValidateSession(token)
	if err != nil {
		t.Fatalf("validate session: %v", err)
	}
	if user != id {
		t.Errorf("validated user = %q, want %q", user, id)
	}
	// Tampering rejected.
	bad := token[:len(token)-2] + "xx"
	if _, err := s.ValidateSession(bad); err != ErrSessionInvalid {
		t.Errorf("tampered token: got %v, want ErrSessionInvalid", err)
	}
	// Unknown jti rejected.
	if _, err := s.ValidateSession("abcd.1234"); err != ErrSessionInvalid {
		t.Errorf("malformed token: got %v, want ErrSessionInvalid", err)
	}
	// Revocation honoured.
	if err := s.RevokeSession(token); err != nil {
		t.Fatalf("revoke: %v", err)
	}
	if _, err := s.ValidateSession(token); err != ErrSessionRevoked {
		t.Errorf("revoked token: got %v, want ErrSessionRevoked", err)
	}
	// Session for unknown user.
	if _, _, err := s.CreateSession("no-such-user"); err != ErrUserNotFound {
		t.Errorf("unknown user session: got %v, want ErrUserNotFound", err)
	}
}

func TestRecordResultAtomic(t *testing.T) {
	s := newTestStore(t)
	white, _, _ := s.CreateOrGetUser("eve")
	black, _, _ := s.CreateOrGetUser("frank")
	moves := []Move{
		{MatchID: "m1", Ply: 1, UCI: "e2e4", SAN: "e4", MsSpent: 500},
		{MatchID: "m1", Ply: 2, UCI: "e7e5", SAN: "e5", MsSpent: 300},
	}
	result := GameResult{
		MatchID:  "m1",
		WhiteID:  white,
		BlackID:  black,
		WinnerID: white,
		Reason:   "checkmate",
		WhiteElo: 1510,
		BlackElo: 1490,
		Moves:    moves,
	}
	if err := s.RecordResult(result); err != nil {
		t.Fatalf("record result: %v", err)
	}
	// Verify match persisted.
	var winner, reason string
	if err := s.db.QueryRow(`SELECT winner_id, reason FROM matches WHERE id = ?`, "m1").Scan(&winner, &reason); err != nil {
		t.Fatalf("match not persisted: %v", err)
	}
	if winner != white || reason != "checkmate" {
		t.Errorf("match fields: winner=%q reason=%q", winner, reason)
	}
	// Verify moves persisted.
	var mvCount int
	s.db.QueryRow(`SELECT COUNT(*) FROM moves WHERE match_id = ?`, "m1").Scan(&mvCount)
	if mvCount != 2 {
		t.Errorf("moves = %d, want 2", mvCount)
	}
	// Verify rating history + counters.
	var wGames, bGames int
	s.db.QueryRow(`SELECT games_played FROM counters WHERE user_id = ?`, white).Scan(&wGames)
	s.db.QueryRow(`SELECT games_played FROM counters WHERE user_id = ?`, black).Scan(&bGames)
	if wGames != 1 || bGames != 1 {
		t.Errorf("counters: white=%d black=%d", wGames, bGames)
	}
	var ww, wl, wd int
	s.db.QueryRow(`SELECT wins, losses, draws FROM counters WHERE user_id = ?`, white).Scan(&ww, &wl, &wd)
	if ww != 1 || wl != 0 || wd != 0 {
		t.Errorf("white counters: w=%d l=%d d=%d", ww, wl, wd)
	}
	var bw, bl, bd int
	s.db.QueryRow(`SELECT wins, losses, draws FROM counters WHERE user_id = ?`, black).Scan(&bw, &bl, &bd)
	if bw != 0 || bl != 1 || bd != 0 {
		t.Errorf("black counters: w=%d l=%d d=%d", bw, bl, bd)
	}
}

func TestRecordResultRollback(t *testing.T) {
	s := newTestStore(t)
	white, _, _ := s.CreateOrGetUser("grace")
	black, _, _ := s.CreateOrGetUser("heidi")
	// There are 5 operations: match + 2 moves + 2*(history+counter)=6 => 1+2+4=7 total.
	// Inject failure at op 2: everything must roll back.
	s.failNext(2)
	result := GameResult{
		MatchID:  "m2",
		WhiteID:  white,
		BlackID:  black,
		WinnerID: white,
		Reason:   "resignation",
		WhiteElo: 1600,
		BlackElo: 1400,
		Moves:    []Move{{Ply: 1, UCI: "e2e4", SAN: "e4", MsSpent: 100}},
	}
	if err := s.RecordResult(result); err == nil {
		t.Errorf("injected failure should return an error")
	}
	// Nothing may have persisted.
	var count int
	s.db.QueryRow(`SELECT COUNT(*) FROM matches WHERE id = ?`, "m2").Scan(&count)
	if count != 0 {
		t.Errorf("match persisted after rollback: %d", count)
	}
	s.db.QueryRow(`SELECT COUNT(*) FROM moves WHERE match_id = ?`, "m2").Scan(&count)
	if count != 0 {
		t.Errorf("moves persisted after rollback: %d", count)
	}
	var c int
	s.db.QueryRow(`SELECT COUNT(*) FROM counters WHERE user_id IN (?, ?)`, white, black).Scan(&c)
	if c != 0 {
		t.Errorf("counters persisted after rollback: %d", c)
	}
	// Subsequent write without injection must work.
	s.failNext(0)
	if err := s.RecordResult(result); err != nil {
		t.Fatalf("record result after rollback: %v", err)
	}
}

func TestRecentGamesOrdered(t *testing.T) {
	s := newTestStore(t)
	u, _, _ := s.CreateOrGetUser("ivan")
	opp1, _, _ := s.CreateOrGetUser("opa")
	opp2, _, _ := s.CreateOrGetUser("opb")
	opp3, _, _ := s.CreateOrGetUser("opc")
	now := time.Now()
	insertMatch := func(id, opp, reason string, ended time.Time) {
		s.db.Exec(`INSERT INTO matches(id, white_id, black_id, winner_id, reason, ended_at)
			VALUES (?, ?, ?, ?, ?, ?)`, id, u, opp, u, reason, ended.Format(time.RFC3339))
		s.db.Exec(`INSERT INTO counters(user_id, games_played) VALUES (?,1) ON CONFLICT(user_id) DO UPDATE SET games_played=counters.games_played+1`, u)
	}
	insertMatch("g1", opp1, "draw", now.Add(-3*time.Hour))
	insertMatch("g2", opp2, "resignation", now.Add(-1*time.Hour))
	insertMatch("g3", opp3, "checkmate", now)
	games, err := s.RecentGames(u, 2)
	if err != nil {
		t.Fatalf("recent games: %v", err)
	}
	if len(games) != 2 {
		t.Fatalf("got %d games, want 2", len(games))
	}
	if games[0].ID != "g3" || games[1].ID != "g2" {
		t.Errorf("games not ordered DESC: %v %v", games[0].ID, games[1].ID)
	}
	// n larger than available.
	games, err = s.RecentGames(u, 10)
	if err != nil {
		t.Fatalf("recent games: %v", err)
	}
	if len(games) != 3 {
		t.Errorf("got %d games, want 3", len(games))
	}
	// Unknown user returns empty.
	games, err = s.RecentGames("nobody", 5)
	if err != nil {
		t.Fatalf("recent games unknown: %v", err)
	}
	if len(games) != 0 {
		t.Errorf("unknown user: got %d games, want 0", len(games))
	}
}

func TestTempDBPerTest(t *testing.T) {
	// Each test gets its own DB: create two stores in different temp dirs and
	// confirm they do not see each other's users.
	s1 := newTestStore(t)
	id1, _, err := s1.CreateOrGetUser("shared")
	if err != nil {
		t.Fatalf("s1 create: %v", err)
	}
	s2 := newTestStore(t)
	id2, created, err := s2.CreateOrGetUser("shared")
	if err != nil {
		t.Fatalf("s2 create: %v", err)
	}
	if !created || id1 == id2 {
		t.Errorf("temp DBs are not isolated: id1=%q id2=%q", id1, id2)
	}
}

// Ensure the package compiles against the *sql.DB handle used by tests.
var _ = sql.ErrNoRows
var _ = os.DevNull
