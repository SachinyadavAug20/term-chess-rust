package main

import (
	"fmt"
	"log"
	"os"
	"os/signal"
	"syscall"

	"github.com/gliderlabs/ssh"
)

var (
	version = "dev"
	commit  = "none"
)

func main() {
	addr := os.Getenv("TERMCHESS_SSH_ADDR")
	if addr == "" {
		addr = ":2222"
	}

	sshServer := &ssh.Server{
		Addr:             addr,
		Handler:          sshHandler,
		PasswordHandler:  func(ctx ssh.Context, password string) bool { return true },
		PublicKeyHandler: func(ctx ssh.Context, key ssh.PublicKey) bool { return true },
		Version:          fmt.Sprintf("SSH-2.0-termchess_%s", version),
		IdleTimeout:      0,
		MaxTimeout:       0,
	}

	go func() {
		sig := make(chan os.Signal, 1)
		signal.Notify(sig, syscall.SIGINT, syscall.SIGTERM)
		<-sig
		sshServer.Close()
	}()

	log.Printf("termchess SSH gateway listening on %s", addr)
	if err := sshServer.ListenAndServe(); err != nil {
		log.Fatalf("ssh server: %v", err)
	}
}

func sshHandler(s ssh.Session) {
	cmd := s.Command()
	if len(cmd) == 0 {
		cmd = []string{"help"}
	}

	switch cmd[0] {
	case "version":
		fmt.Fprintf(s, "termchess %s (commit %s)\n", version, commit)
		s.Exit(0)
	case "help", "":
		fmt.Fprintf(s, "=== termchess SSH Gateway ===\n")
		fmt.Fprintf(s, "Version: %s (commit %s)\n", version, commit)
		fmt.Fprintf(s, "\n")
		fmt.Fprintf(s, "Available commands:\n")
		fmt.Fprintf(s, "  version   - show version information\n")
		fmt.Fprintf(s, "  help      - show this help\n")
		fmt.Fprintf(s, "  quit/exit - disconnect\n")
		fmt.Fprintf(s, "\n")
		fmt.Fprintf(s, "To play online, use the termchess TUI client:\n")
		fmt.Fprintf(s, "  termchess --server wss://termchess.fly.dev/ws\n")
		s.Exit(0)
	case "quit", "exit", "q":
		fmt.Fprintf(s, "Goodbye!\n")
		s.Exit(0)
	default:
		fmt.Fprintf(s, "Unknown command: %s\n", cmd[0])
		fmt.Fprintf(s, "Type 'help' for available commands.\n")
		s.Exit(1)
	}
}
