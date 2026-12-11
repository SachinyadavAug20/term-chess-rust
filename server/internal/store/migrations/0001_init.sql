-- 0001_init.sql — initial termchess schema.
-- Every statement is idempotent (IF NOT EXISTS / ON CONFLICT DO NOTHING) so the
-- migration may be re-applied any number of times without drift.

CREATE TABLE IF NOT EXISTS schema_version (
	version INTEGER PRIMARY KEY NOT NULL
);

INSERT INTO schema_version (version) VALUES (1)
	ON CONFLICT(version) DO NOTHING;

CREATE TABLE IF NOT EXISTS users (
	id            TEXT PRIMARY KEY NOT NULL,
	username      TEXT NOT NULL UNIQUE,
	password_hash TEXT NOT NULL DEFAULT '',
	rating        INTEGER NOT NULL DEFAULT 1200,
	created_at    TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS sessions (
	jti         TEXT PRIMARY KEY NOT NULL,
	user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
	expires_at  TEXT NOT NULL,
	revoked_at  TEXT,
	created_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_sessions_user_id ON sessions(user_id);
CREATE INDEX IF NOT EXISTS idx_sessions_expires ON sessions(expires_at);

CREATE TABLE IF NOT EXISTS matches (
	id         TEXT PRIMARY KEY NOT NULL,
	white_id   TEXT NOT NULL REFERENCES users(id),
	black_id   TEXT NOT NULL REFERENCES users(id),
	winner_id  TEXT REFERENCES users(id),
	reason     TEXT NOT NULL,
	ended_at   TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_matches_white ON matches(white_id);
CREATE INDEX IF NOT EXISTS idx_matches_black ON matches(black_id);
CREATE INDEX IF NOT EXISTS idx_matches_ended ON matches(ended_at);

CREATE TABLE IF NOT EXISTS moves (
	id         INTEGER PRIMARY KEY AUTOINCREMENT,
	match_id   TEXT NOT NULL REFERENCES matches(id) ON DELETE CASCADE,
	ply        INTEGER NOT NULL,
	uci        TEXT NOT NULL,
	san        TEXT NOT NULL,
	ms_spent   INTEGER NOT NULL DEFAULT 0,
	played_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_moves_match ON moves(match_id);

CREATE TABLE IF NOT EXISTS rating_history (
	id             INTEGER PRIMARY KEY AUTOINCREMENT,
	user_id        TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
	match_id       TEXT NOT NULL REFERENCES matches(id),
	rating_after   INTEGER NOT NULL,
	changed_at     TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_rating_history_user ON rating_history(user_id, changed_at);

CREATE TABLE IF NOT EXISTS counters (
	user_id       TEXT PRIMARY KEY NOT NULL REFERENCES users(id) ON DELETE CASCADE,
	games_played  INTEGER NOT NULL DEFAULT 0,
	wins          INTEGER NOT NULL DEFAULT 0,
	losses        INTEGER NOT NULL DEFAULT 0,
	draws         INTEGER NOT NULL DEFAULT 0,
	updated_at    TEXT NOT NULL DEFAULT (datetime('now'))
);
