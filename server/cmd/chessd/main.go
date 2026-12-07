package main

import "fmt"

var (
	version = "dev"
	commit  = "none"
)

func main() {
	fmt.Printf("chessd version %s (commit %s)\n", version, commit)
}
