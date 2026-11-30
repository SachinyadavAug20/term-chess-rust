// Package observability provides structured logging, metrics, and request IDs.
package observability

import (
	"log/slog"
	"os"
)

// levelNames maps TERMCHESS_LOG_LEVEL to a slog.Level.
var levelNames = map[string]slog.Level{
	"debug": slog.LevelDebug,
	"info":  slog.LevelInfo,
	"warn":  slog.LevelWarn,
	"error": slog.LevelError,
}

// parseLevel resolves TERMCHESS_LOG_LEVEL to a slog.Level, defaulting to info.
func parseLevel(level string) slog.Level {
	l, ok := levelNames[level]
	if !ok {
		return slog.LevelInfo
	}
	return l
}

// LevelVar is a mutable slog.Level satisfying slog.Leveler.
type LevelVar struct{ v slog.Level }

func (lv LevelVar) Level() slog.Level { return lv.v }
func (lv *LevelVar) Set(l slog.Level) { lv.v = l }

// NewLogger returns a slog logger. JSON is used in prod, text in dev/test.
// The level is taken from TERMCHESS_LOG_LEVEL (default info).
func NewLogger(env, level string) *slog.Logger {
	lvl := LevelVar{v: parseLevel(level)}
	opts := &slog.HandlerOptions{Level: lvl}
	var handler slog.Handler
	switch env {
	case "prod":
		handler = slog.NewJSONHandler(os.Stdout, opts)
	default:
		handler = slog.NewTextHandler(os.Stdout, opts)
	}
	return slog.New(handler)
}
