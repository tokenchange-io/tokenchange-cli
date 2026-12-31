# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2027-01-01

### Added

- `billing transactions` shows the model and endpoint of each spend and earn entry.

## [0.4.0] - 2026-12-30

### Added

- Model lists show free and uncensored endpoint properties, and `--capability uncensored` filters
  models and endpoints or declares the provider-reported capability on provider endpoints.

## [0.3.1] - 2026-12-18

### Added

- `launch` configures launched coding agents to assume a 512K-token context window by default. Use
  `--context-window <TOKENS>` to override it; plain token counts and binary `K`/`M` suffixes such
  as `256K` or `1M` are accepted. Claude Code receives `CLAUDE_CODE_MAX_CONTEXT_TOKENS`, Codex
  receives catalog `context_window`/`max_context_window` and a `model_context_window` override,
  OpenCode models set `limit.context`, and Aider loads a temporary model-metadata file with
  `max_input_tokens`.

## [0.3.0] - 2026-12-14

### Added

- `launch` runs Claude Code, Codex, OpenCode, or Aider with session-only TokenChange configuration,
  cross-platform child-process handling, Ctrl-C supervision, Windows `.cmd`/`.bat` shim resolution,
  and exit-code propagation. Launch uses an inference key rather than the management API token,
  discovers all models available through `/v1/models`, and exposes them in each agent's
  model-switching interface. A per-context inference key is reused from the OS keychain, or
  provisioned as `tokenchange-launcher-key` after checking the management token's `keys:write`
  scope. Explicit `ask_` keys remain optional overrides. Logout revokes the CLI-provisioned
  launcher key before deleting local credentials, without revoking the management token. Known
  production and staging management contexts select their corresponding inference endpoints
  together; custom contexts require explicit inference URLs rather than silently using production.
- `auth logout --force` clears local credentials even when remote launcher-key revocation fails.
- `provider endpoints update --bearer-token-from-env` explicitly reads a new upstream bearer token
  from `TOKENCHANGE_PROVIDER_BEARER_TOKEN` instead of implicitly overwriting the existing token from
  an ambient environment variable.

### Changed

- `keys rotate` now prompts for confirmation and accepts `--yes`, matching `keys revoke` and
  `provider endpoints delete`.
- Plaintext `http://` base URLs are restricted to loopback hosts (`localhost`, `127.0.0.1`, `::1`),
  and HTTP redirects are disabled for API requests.
- `update` and `update --check` now both emit `current_version`, `latest_version`, and `status`, and
  honor `--timeout`.
- `completions` now rejects `--json` instead of printing raw shell scripts when `--json` is passed.

### Fixed

- Fixed `keys list` human output not displaying key prefixes, preserved validation and price-change
  fields on endpoint detail views, and ignored `BrokenPipe` when piping output.
- Validated resource IDs, RFC3339 `--expires-at` timestamps, exact decimal pricing bounds, and
  tokens against whitespace/control characters; redacted secrets in `Debug` output; and wrote the
  interactive `auth login` prompt to `stderr` so `--json auth login` emits valid JSON on `stdout`.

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
