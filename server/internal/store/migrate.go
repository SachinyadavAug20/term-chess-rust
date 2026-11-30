package store

import (
	"database/sql"
	_ "embed"
	"fmt"

	_ "modernc.org/sqlite"
)

//go:embed migrations/0001_init.sql
var schemaSQL string

const schemaVersion = 1

// Migrate applies the embedded schema to db. All statements are idempotent so
// re-applying is a no-op; schema_version records the applied version.
func Migrate(db *sql.DB) error {
	if _, err := db.Exec(schemaSQL); err != nil {
		return fmt.Errorf("apply schema: %w", err)
	}
	// Confirm schema_version is recorded.
	var v int
	if err := db.QueryRow(`SELECT version FROM schema_version LIMIT 1`).Scan(&v); err != nil {
		return fmt.Errorf("read schema_version: %w", err)
	}
	if v != schemaVersion {
		return fmt.Errorf("schema version %d, want %d", v, schemaVersion)
	}
	return nil
}

// openSchema applies PRAGMAs (WAL, busy_timeout, foreign_keys) then migrates.
func openSchema(db *sql.DB) error {
	if _, err := db.Exec(`PRAGMA journal_mode=WAL`); err != nil {
		return fmt.Errorf("wal: %w", err)
	}
	if _, err := db.Exec(`PRAGMA busy_timeout=5000`); err != nil {
		return fmt.Errorf("busy_timeout: %w", err)
	}
	if _, err := db.Exec(`PRAGMA foreign_keys=ON`); err != nil {
		return fmt.Errorf("foreign_keys: %w", err)
	}
	if _, err := db.Exec(`PRAGMA synchronous=NORMAL`); err != nil {
		return fmt.Errorf("synchronous: %w", err)
	}
	return Migrate(db)
}
