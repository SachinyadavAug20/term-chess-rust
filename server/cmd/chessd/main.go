// Command chessd is the authoritative termchess game server.
package main

import (
	"flag"
	"fmt"
	"log/slog"
	"os"

	"github.com/termchess/chess/server/internal/config"
	"github.com/termchess/chess/server/internal/observability"
	"github.com/termchess/chess/server/internal/transport/ws"
)

// Set via -ldflags at build time.
var (
	version = "dev"
	commit  = "none"
)

func main() {
	showVersion := flag.Bool("version", false, "print version and exit")
	flag.Parse()

	if *showVersion {
		fmt.Printf("chessd %s (%s)\n", version, commit)
		return
	}

	args := flag.Args()
	if len(args) > 0 && args[0] == "healthcheck" {
		hcAddr := ""
		if len(args) > 1 {
			hcAddr = args[1]
		}
		os.Exit(healthcheck(hcAddr))
		return
	}

	cfg, err := config.Load()
	if err != nil {
		slog.Error("invalid configuration", "error", err)
		os.Exit(1)
	}

	logger := observability.NewLogger(cfg.Env, cfg.LogLevel)
	metrics := observability.NewMetrics()

	listenAddr := cfg.Addr

	srv := ws.New(listenAddr, logger, metrics, version, commit)
	if err := srv.Run(); err != nil {
		slog.Error("server exited", "error", err)
		os.Exit(1)
	}
}
