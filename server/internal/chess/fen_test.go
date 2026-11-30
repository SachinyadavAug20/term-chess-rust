package chess

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

var fenCorpus = []string{
	"start",
	"kiwipete",
	"ep-pin",
	"promotion",
	"stalemate",
	"checkmate",
}

func TestFENCorpusRoundTrip(t *testing.T) {
	for _, name := range fenCorpus {
		data, err := os.ReadFile(filepath.Join("testdata", "fen", name+".txt"))
		if err != nil {
			t.Fatalf("read %s: %v", name, err)
		}
		want := strings.TrimSpace(string(data))
		b, err := ParseFEN(want)
		if err != nil {
			t.Fatalf("%s: ParseFEN failed: %v", name, err)
		}
		got := b.FEN()
		if got != want {
			t.Errorf("%s: FEN round-trip mismatch:\n  got:  %q\n  want: %q", name, got, want)
		}
		// parse again idempotent
		b2, err := ParseFEN(got)
		if err != nil {
			t.Fatalf("%s: re-parse failed: %v", name, err)
		}
		if b2.FEN() != want {
			t.Errorf("%s: second round-trip mismatch", name)
		}
	}
}

func TestFENMalformed(t *testing.T) {
	bad := []string{
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 extra",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR x KQkq - 0 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkqX - 0 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KK - 0 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq z9 0 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - -1 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 0",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - abc 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPPP/RNBQKBNR w KQkq - 0 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBN w KQkq - 0 1",
		"Pnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNp w KQkq - 0 1",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq e7 0 1",
		"rnbqkbnr/pppppppp/8/8/8/4Q3/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
		"",
		"   ",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w K- - 0 1",
		"rnbqkbnr/pppppppp/8/8/8/PPPPPPPP/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
	}
	var fenErr *FENError
	for i, s := range bad {
		_, err := ParseFEN(s)
		if err == nil {
			t.Errorf("bad[%d] %q should be rejected", i, s)
			continue
		}
		if !errors.As(err, &fenErr) {
			t.Errorf("bad[%d] %q: error %T not *FENError", i, s, err)
		}
	}
}

func TestFENNoPanic(t *testing.T) {
	// Adversarial inputs must not panic.
	inputs := []string{
		"%&*(", "w", "w KQkq - 0 1", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR",
		"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1 w KQkq - 0 1",
	}
	for _, s := range inputs {
		_, err := ParseFEN(s)
		if err == nil {
			t.Errorf("should reject %q", s)
		}
	}
}
