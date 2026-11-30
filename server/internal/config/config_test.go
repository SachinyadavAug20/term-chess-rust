package config

import (
	"strings"
	"testing"
)

func TestLoadDefaults(t *testing.T) {
	cfg, err := LoadFrom(func(string) (string, bool) { return "", false })
	if err != nil {
		t.Fatalf("LoadFrom defaults: %v", err)
	}
	if cfg.Env != EnvDev {
		t.Fatalf("env = %q, want %q", cfg.Env, EnvDev)
	}
	if cfg.Addr != "127.0.0.1:8080" {
		t.Fatalf("addr = %q", cfg.Addr)
	}
}

func TestLoadProdRequiresSecret(t *testing.T) {
	_, err := LoadFrom(func(k string) (string, bool) {
		if k == "TERMCHESS_ENV" {
			return "prod", true
		}
		if k == "TERMCHESS_AUTH_SECRET" {
			return "", true
		}
		return "", false
	})
	if err == nil {
		t.Fatal("expected error for prod without secret")
	}
	if !strings.Contains(err.Error(), "AUTH_SECRET") {
		t.Fatalf("expected AUTH_SECRET error, got %v", err)
	}
}

func TestLoadProdWithSecret(t *testing.T) {
	cfg, err := LoadFrom(func(k string) (string, bool) {
		if k == "TERMCHESS_ENV" {
			return "prod", true
		}
		if k == "TERMCHESS_AUTH_SECRET" {
			return "0123456789abcdef", true
		}
		return "", false
	})
	if err != nil {
		t.Fatalf("LoadFrom prod with secret: %v", err)
	}
	if cfg.Env != EnvProd {
		t.Fatalf("env = %q", cfg.Env)
	}
	if len(cfg.AuthSecret) < 16 {
		t.Fatalf("auth secret too short: %d", len(cfg.AuthSecret))
	}
}

func TestCHESSAliasAccepted(t *testing.T) {
	cfg, err := LoadFrom(func(k string) (string, bool) {
		if k == "CHESS_ADDR" {
			return "10.0.0.1:9000", true
		}
		return "", false
	})
	if err != nil {
		t.Fatalf("CHESS_ADDR alias: %v", err)
	}
	if cfg.Addr != "10.0.0.1:9000" {
		t.Fatalf("addr = %q", cfg.Addr)
	}
}

func TestInvalidEnv(t *testing.T) {
	_, err := LoadFrom(func(k string) (string, bool) {
		if k == "TERMCHESS_ENV" {
			return "staging", true
		}
		return "", false
	})
	if err == nil {
		t.Fatal("expected error for invalid env")
	}
}

func TestInvalidLogLevel(t *testing.T) {
	_, err := LoadFrom(func(k string) (string, bool) {
		if k == "TERMCHESS_LOG_LEVEL" {
			return "verbose", true
		}
		return "", false
	})
	if err == nil {
		t.Fatal("expected error for invalid log level")
	}
}
