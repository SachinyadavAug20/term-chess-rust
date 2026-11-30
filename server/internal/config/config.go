// Package config loads and validates process configuration from the environment.
//
// The canonical environment prefix is TERMCHESS_. Legacy CHESS_ names are
// accepted as deprecated aliases during v0.x and removed in v1.0.
package config

import (
	"errors"
	"fmt"
	"os"
	"strings"
)

// Environment names accepted by TERMCHESS_ENV.
const (
	EnvDev  = "dev"
	EnvProd = "prod"
	EnvTest = "test"
)

// ErrInvalidConfig is returned for configuration that parses but cannot be used.
var ErrInvalidConfig = errors.New("config: invalid configuration")

// Config is the fully resolved process configuration.
type Config struct {
	Addr              string
	DBPath            string
	Env               string
	LogLevel          string
	AuthSecret        string
	AllowedOrigin     string
	QueueTickMS       int
	DisconnectGraceMS int
	MaxMatches        int
}

// Load reads configuration from the environment and validates it.
func Load() (Config, error) {
	return LoadFrom(os.LookupEnv)
}

// LoadFrom is Load with an injectable lookup function, for tests.
func LoadFrom(lookup func(string) (string, bool)) (Config, error) {
	cfg := Config{
		Addr:              env(lookup, "127.0.0.1:8080", "ADDR"),
		DBPath:            env(lookup, "./chess.db", "DB"),
		Env:               env(lookup, EnvDev, "ENV"),
		LogLevel:          env(lookup, "info", "LOG_LEVEL"),
		AuthSecret:        env(lookup, "", "AUTH_SECRET"),
		AllowedOrigin:     env(lookup, "*", "ALLOWED_ORIGIN"),
		QueueTickMS:       1000,
		DisconnectGraceMS: 30000,
		MaxMatches:        10000,
	}

	switch cfg.Env {
	case EnvDev, EnvProd, EnvTest:
	default:
		return Config{}, fmt.Errorf("%w: TERMCHESS_ENV must be one of dev|prod|test, got %q", ErrInvalidConfig, cfg.Env)
	}

	if strings.TrimSpace(cfg.Addr) == "" {
		return Config{}, fmt.Errorf("%w: TERMCHESS_ADDR must not be empty", ErrInvalidConfig)
	}

	switch strings.ToLower(cfg.LogLevel) {
	case "debug", "info", "warn", "error":
		cfg.LogLevel = strings.ToLower(cfg.LogLevel)
	default:
		return Config{}, fmt.Errorf("%w: TERMCHESS_LOG_LEVEL must be debug|info|warn|error, got %q", ErrInvalidConfig, cfg.LogLevel)
	}

	if cfg.Env == EnvProd && len(cfg.AuthSecret) < 16 {
		return Config{}, fmt.Errorf("%w: TERMCHESS_AUTH_SECRET is required (>=16 chars) when TERMCHESS_ENV=prod", ErrInvalidConfig)
	}

	return cfg, nil
}

// env resolves TERMCHESS_<suffix>, then the deprecated CHESS_<suffix>, then def.
func env(lookup func(string) (string, bool), def, suffix string) string {
	if v, ok := lookup("TERMCHESS_" + suffix); ok && v != "" {
		return v
	}
	if v, ok := lookup("CHESS_" + suffix); ok && v != "" {
		fmt.Fprintf(os.Stderr, "warning: CHESS_%s is deprecated; use TERMCHESS_%s\n", suffix, suffix)
		return v
	}
	return def
}
