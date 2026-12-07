// Command uvovectors runs the UVO conformance vectors against the Go SDK and
// prints a summary. It exits non-zero when any case fails.
//
//	go run ./cmd/uvovectors E:\gh\uvo\conformance\vectors
package main

import (
	"fmt"
	"os"
	"strings"

	"github.com/uvo-protocol/uvo-sdk-go/uvo"
)

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: uvovectors <vectors-directory>")
		os.Exit(2)
	}
	dir := os.Args[1]

	ok, messages := uvo.VerifyVectors(dir)
	passed, failed := 0, 0
	for _, m := range messages {
		fmt.Println(m)
		switch {
		case strings.HasPrefix(m, "ok"):
			passed++
		case strings.HasPrefix(m, "FAIL"):
			failed++
		}
	}

	fmt.Printf("\nuvovectors: %d passed, %d failed\n", passed, failed)
	if !ok {
		fmt.Fprintln(os.Stderr, "uvovectors: FAILED")
		os.Exit(1)
	}
	fmt.Println("uvovectors: OK")
}
