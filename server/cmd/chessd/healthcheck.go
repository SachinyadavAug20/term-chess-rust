package main

import (
	"fmt"
	"io"
	"net/http"
	"os"
	"strings"
	"time"
)

// healthcheck performs one HTTP GET to addr/healthz and exits 0 on success.
func healthcheck(addr string) int {
	if addr == "" {
		addr = "127.0.0.1:8080"
	}
	if !strings.Contains(addr, "://") {
		addr = "http://" + addr
	}
	client := &http.Client{Timeout: 2 * time.Second}
	resp, err := client.Get(addr + "/healthz")
	if err != nil {
		fmt.Fprintln(os.Stderr, "healthcheck failed:", err)
		return 1
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(resp.Body)
	if resp.StatusCode == http.StatusOK {
		fmt.Println("healthcheck ok:", strings.TrimSpace(string(body)))
		return 0
	}
	fmt.Fprintf(os.Stderr, "healthcheck failed: %s %s\n", resp.Status, strings.TrimSpace(string(body)))
	return 1
}
