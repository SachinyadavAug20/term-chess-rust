package store

import (
	"database/sql"
	"path/filepath"
	"testing"
)

func TestMigrate(t *testing.T) {
	path := filepath.Join(t.TempDir(), "migrate.db")
	db, err := sql.Open("sqlite", path)
	if err != nil {
		t.Fatalf("open: %v", err)
	}
	defer db.Close()
	if err := Migrate(db); err != nil {
		t.Fatalf("migrate: %v", err)
	}
	// schema_version recorded.
	var v int
	if err := db.QueryRow(`SELECT version FROM schema_version LIMIT 1`).Scan(&v); err != nil {
		t.Fatalf("read schema_version: %v", err)
	}
	if v != 1 {
		t.Errorf("schema_version = %d, want 1", v)
	}
	// All expected tables exist.
	tables := []string{"users", "sessions", "matches", "moves", "rating_history", "counters"}
	for _, tbl := range tables {
		var name string
		if err := db.QueryRow(`SELECT name FROM sqlite_master WHERE type='table' AND name = ?`, tbl).Scan(&name); err != nil {
			t.Errorf("table %s missing: %v", tbl, err)
		}
	}
}

func TestMigrateIdempotent(t *testing.T) {
	path := filepath.Join(t.TempDir(), "idem.db")
	db, err := sql.Open("sqlite", path)
	if err != nil {
		t.Fatalf("open: %v", err)
	}
	defer db.Close()
	if err := Migrate(db); err != nil {
		t.Fatalf("migrate 1: %v", err)
	}
	if err := Migrate(db); err != nil {
		t.Fatalf("migrate 2: %v", err)
	}
	if err := Migrate(db); err != nil {
		t.Fatalf("migrate 3: %v", err)
	}
	var count int
	db.QueryRow(`SELECT COUNT(*) FROM schema_version`).Scan(&count)
	if count != 1 {
		t.Errorf("schema_version rows = %d, want 1", count)
	}
	var v int
	db.QueryRow(`SELECT version FROM schema_version LIMIT 1`).Scan(&v)
	if v != 1 {
		t.Errorf("schema_version = %d after re-migrate, want 1", v)
	}
}
