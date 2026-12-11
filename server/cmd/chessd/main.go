package main

import (
	"log/slog"
	"os"

	"github.com/termchess/chess/server/internal/config"
	"github.com/termchess/chess/server/internal/logging"
	"github.com/termchess/chess/server/internal/match"
	"github.com/termchess/chess/server/internal/matchmaking"
	"github.com/termchess/chess/server/internal/server"
	"github.com/termchess/chess/server/internal/store"
)

func main() {
	cfg, err := config.Load()
	if err != nil {
		slog.Error("failed to load config", "err", err)
		os.Exit(1)
	}

	logger := logging.NewLogger(string(cfg.Env), cfg.LogLevel)

	// SQLite store: users, sessions, matches, moves, ratings.
	s, err := store.Open(cfg.DB, cfg.AuthSecret)
	if err != nil {
		logger.Error("failed to open store", "err", err)
		os.Exit(1)
	}
	defer s.Close()

	// Score-based matchmaking with expanding Elo tolerance.
	strategy := matchmaking.ScoreBasedMatching{}

	// Game manager: active matches, queues, friend rooms.
	manager := match.New(strategy, s, nil, nil)

	srv := server.New(cfg, logger, manager, s)
	if err := srv.ListenAndServe(); err != nil {
		logger.Error("server exited with error", "err", err)
		os.Exit(1)
	}
}
