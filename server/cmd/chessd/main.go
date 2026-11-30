// Command chessd is the authoritative termchess game server.
//
// TICKET-01 bootstrap: version reporting only. TICKET-03 adds configuration,
// logging, health endpoints, and graceful shutdown.
package main

import (
	"flag"
	"fmt"
	"os"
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

	fmt.Printf("chessd %s (%s)\n", version, commit)
	os.Exit(0)
}
