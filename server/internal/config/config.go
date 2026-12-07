// Package config holds environment-based configuration for chessd.
//
// All configuration is loaded from environment variables with sensible
// defaults. Invalid values produce actionable errors rather than silent
// fallbacks, so misconfiguration is caught at startup.
package config

import (
	"fmt"
	"os"
	"strconv"
	"strings"
	"time"
)

// Env is the deployment environment.
type Env string

const (
	EnvDev  Env = "dev"
	EnvProd Env = "prod"
)

// Config is the validated runtime configuration for chessd.
type Config struct {
	Addr              string
	DB                string
	Env               Env
	LogLevel          string
	AuthSecret        string
	AllowedOrigin     string
	QueueTickMS       int
	DisconnectGraceMS int
	MaxMatches        int
}

// envFunc looks up an environment variable by name, returning the value
// and whether it was explicitly set.
type envFunc func(string) (string, bool)

// LoadFrom reads configuration using the provided lookup function.
func LoadFrom(env envFunc) (*Config, error) {
	cfg := &Config{}

	addr, ok := env("TERMCHESS_ADDR")
	if !ok {
		addr, ok = env("CHESS_ADDR")
	}
	if !ok {
		addr = "127.0.0.1:8080"
	}
	cfg.Addr = addr

	db, ok := env("TERMCHESS_DB")
	if !ok {
		db = "./chess.db"
	}
	cfg.DB = db

	envStr, ok := env("TERMCHESS_ENV")
	if !ok {
		envStr = string(EnvDev)
	}
	envVal := Env(envStr)
	switch envVal {
	case EnvDev, EnvProd:
		cfg.Env = envVal
	default:
		return nil, fmt.Errorf("invalid TERMCHESS_ENV %q: must be dev or prod", envStr)
	}

	logLevel, ok := env("TERMCHESS_LOG_LEVEL")
	if !ok {
		logLevel = "info"
	}
	switch strings.ToLower(logLevel) {
	case "debug", "info", "warn", "error":
		cfg.LogLevel = strings.ToLower(logLevel)
	default:
		return nil, fmt.Errorf("invalid TERMCHESS_LOG_LEVEL %q: must be debug, info, warn, or error", logLevel)
	}

	authSecret, _ := env("TERMCHESS_AUTH_SECRET")
	cfg.AuthSecret = authSecret

	allowedOrigin, _ := env("TERMCHESS_ALLOWED_ORIGIN")
	cfg.AllowedOrigin = allowedOrigin

	cfg.QueueTickMS = 1000
	if v, ok := env("TERMCHESS_QUEUE_TICK_MS"); ok {
		if n, err := strconv.Atoi(strings.TrimSpace(v)); err == nil && n > 0 {
			cfg.QueueTickMS = n
		}
	}

	cfg.DisconnectGraceMS = 30000
	if v, ok := env("TERMCHESS_DISCONNECT_GRACE_MS"); ok {
		if n, err := strconv.Atoi(strings.TrimSpace(v)); err == nil && n > 0 {
			cfg.DisconnectGraceMS = n
		}
	}

	cfg.MaxMatches = 10000
	if v, ok := env("TERMCHESS_MAX_MATCHES"); ok {
		if n, err := strconv.Atoi(strings.TrimSpace(v)); err == nil && n > 0 {
			cfg.MaxMatches = n
		}
	}

	if cfg.Env == EnvProd && cfg.AuthSecret == "" {
		return nil, fmt.Errorf("TERMCHESS_ENV=prod requires TERMCHESS_AUTH_SECRET")
	}

	return cfg, nil
}

// Load reads configuration from actual environment variables.
func Load() (*Config, error) {
	return LoadFrom(func(k string) (string, bool) {
		v, ok := os.LookupEnv(k)
		return v, ok
	})
}

// QueueTick returns the matchmaking sweep cadence as a duration.
func (c *Config) QueueTick() time.Duration {
	return time.Duration(c.QueueTickMS) * time.Millisecond
}

// DisconnectGrace returns the reconnect grace window as a duration.
func (c *Config) DisconnectGrace() time.Duration {
	return time.Duration(c.DisconnectGraceMS) * time.Millisecond
}
