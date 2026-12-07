# Plan 018 — Schema-tolerant config loading

## Terminactory pattern
`terminactory/src/settings.rs` `load_or_create` — every field loads independently; one bad value costs only that setting, with a note. Unknown fields ignored. Old files load with defaults for missing fields.

## Current chess state
`client/src/config.rs` `load_config` parses CLI + env manually. If a value is invalid it returns `ConfigError::InvalidColor` and the app may fail to start. No per-field tolerance, no "bad file → defaults + note" behavior.

## Proposed transformation
Refactor config loading to be schema-tolerant:
- Every config field loads independently via a `field<T>` helper (like terminactory).
- Bad value → default for that field + note collected and printed at startup.
- Unknown fields ignored.
- Old config files load with defaults for missing fields.
- CLI flags still override settings.json values.
- `--show-config` includes source and any notes.

## Files
- `client/src/config.rs` (refactor `load_config` to per-field tolerance)
- `client/src/settings.rs` (reuse `field<T>` helper; share pattern)
- `client/src/main.rs` (print notes at startup, don't fail on bad config)

## Tests
- `bad_color_value_falls_back_to_auto_with_note`
- `unknown_config_fields_ignored`
- `old_config_without_new_fields_loads`
- `cli_flag_overrides_settings_json`
- `multiple_bad_values_each_get_separate_note`

## Acceptance
- `cargo test --lib` passes; corrupt config doesn't prevent startup; each bad field noted individually; CLI overrides respected.
