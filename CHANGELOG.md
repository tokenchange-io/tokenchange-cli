# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-14

### Added

- `auth contexts` lists saved base-URL contexts and marks the active one.
- `completions <SHELL>` prints a shell completion script for bash, zsh, fish, PowerShell, or elvish.
- `keys revoke` and `provider endpoints delete` prompt for confirmation before running and accept
  `--yes` to skip it. Without `--yes` they refuse to run when standard input is not a terminal.

### Changed

- Human-readable output now uses resource-specific list columns and labelled resource details,
  omits secondary metadata, and keeps IDs, URLs, and secrets on a single line.
- Monetary microcredit fields are shown as whole credits in human output; exact integers remain in
  `--json`.
- `models list --capability` and `models endpoints list --capability` validate against the known
  capability values.
- Failures now use stable, category-specific exit codes for scripting.

## [0.1.1] - 2026-12-14

### Added

- `auth status` shows the effective context, credential availability, and active overrides.
- Successful logins save an active base-URL context for subsequent commands.
- `auth switch <BASE_URL>` selects another previously saved login.
- Login verifies tokens with `GET /v1/me` before changing saved credentials and returns the
  associated user ID, API token ID, and scopes.

### Changed

- Successful command output now defaults to human-readable tables. Use `--json` for JSON and
  `--json --compact` for one-line JSON scripting output.

## [0.1.0] - 2026-12-14

### Added

- Initial `tokenchange` command with API-token authentication.
- Secure `auth login` and `auth logout` commands backed by the OS keychain.
- Per-base-URL credentials, with `--api-token` and `TOKENCHANGE_API_TOKEN` overrides.
- `update --check` and self-updates from GitHub Releases.
- Cross-platform release builds for Linux, macOS, and Windows.
- Commands for model, inference-key, usage, billing, and provider operations.
- JSON output, pagination options, request IDs, and idempotency-key support.
