package logging

import (
	"testing"
)

func TestNewLoggerProd(t *testing.T) {
	logger := NewLogger("prod", "info")
	if logger == nil {
		t.Fatal("expected non-nil logger")
	}
}

func TestNewLoggerDev(t *testing.T) {
	logger := NewLogger("dev", "debug")
	if logger == nil {
		t.Fatal("expected non-nil logger")
	}
}

func TestNewLoggerInvalidLevel(t *testing.T) {
	logger := NewLogger("dev", "invalid")
	if logger == nil {
		t.Fatal("expected non-nil logger for invalid level")
	}
}
