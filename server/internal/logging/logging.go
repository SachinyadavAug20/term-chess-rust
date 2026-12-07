package logging

import (
	"io"
	"log/slog"
	"os"
)

// NewLogger creates a slog logger based on the environment.
func NewLogger(env, level string) *slog.Logger {
	var lvl slog.Level
	switch level {
	case "debug":
		lvl = slog.LevelDebug
	case "warn":
		lvl = slog.LevelWarn
	case "error":
		lvl = slog.LevelError
	default:
		lvl = slog.LevelInfo
	}

	var handler slog.Handler
	if env == "prod" {
		handler = slog.NewJSONHandler(os.Stdout, &slog.HandlerOptions{Level: lvl})
	} else {
		handler = slog.NewTextHandler(os.Stdout, &slog.HandlerOptions{Level: lvl})
	}

	return slog.New(handler)
}

// NopWriter returns an io.Writer that discards all data.
func NopWriter() io.Writer {
	return nopWriter{}
}

type nopWriter struct{}

func (nopWriter) Write(p []byte) (int, error) { return len(p), nil }

// LoggerWriter wraps a slog.Logger as an io.Writer, writing each line at Info level.
type LoggerWriter struct {
	logger *slog.Logger
}

func (lw *LoggerWriter) Write(p []byte) (int, error) {
	lw.logger.Info(string(p))
	return len(p), nil
}

// NewLoggerWriter wraps a slog.Logger as an io.Writer.
func NewLoggerWriter(logger *slog.Logger) *LoggerWriter {
	return &LoggerWriter{logger: logger}
}
