package main

import (
	"log/slog"
	"os"

	"github.com/termchess/chess/server/internal/config"
	"github.com/termchess/chess/server/internal/logging"
	"github.com/termchess/chess/server/internal/server"
)

func main() {
	cfg, err := config.Load()
	if err != nil {
		slog.Error("failed to load config", "err", err)
		os.Exit(1)
	}

	logger := logging.NewLogger(string(cfg.Env), cfg.LogLevel)

	srv := server.New(cfg, logger)
	if err := srv.ListenAndServe(); err != nil {
		logger.Error("server exited with error", "err", err)
		os.Exit(1)
	}
}
