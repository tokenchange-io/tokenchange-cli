# TokenChange CLI

**The TokenChange platform, at your terminal.**

[![CI](https://github.com/tokenchange-io/tokenchange-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/tokenchange-io/tokenchange-cli/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Explore models, manage inference keys, track usage and billing, and operate provider resources—all
from one fast, native CLI. Secure by default and built for both humans and automation.

## Why TokenChange CLI?

- **Secure by default.** OS keychain storage, no-echo login, and environment overrides.
- **Human first.** Concise, resource-specific output with copyable IDs, credits shown as credits, and opt-in JSON for scripts.
- **Automation-ready.** Compact JSON, stable exit codes, request IDs, and idempotent mutations.
- **Safe by default.** Destructive commands confirm before running and support `--yes`.
- **Cross-platform.** Native builds for Linux, macOS, and Windows, with shell completions.
- **Easy to update.** Check for releases or self-update with `tokenchange update`.

## Install

```sh
cargo install tokenchange-cli
```

Or download a prebuilt binary for Linux, macOS, or Windows from
[GitHub Releases](https://github.com/tokenchange-io/tokenchange-cli/releases/latest).

## Quick start

Create an API token in the TokenChange dashboard under **Account → API tokens**, then:

```sh
tokenchange auth login
tokenchange models list
tokenchange billing balance
```

Your token stays in the operating system keychain—never in a plaintext config file.

## Commands at a glance

| Command | Description |
| --- | --- |
| `tokenchange auth` | Log in, inspect and switch base-URL contexts, and log out |
| `tokenchange models` | Browse public models and their inference endpoints |
| `tokenchange keys` | Manage inference keys |
| `tokenchange usage` | Read inference usage |
| `tokenchange billing` | Read credit balance and billing transactions |
| `tokenchange provider` | Manage provider endpoints and view earnings |
| `tokenchange launch` | Run coding agents with session-only TokenChange configuration |
| `tokenchange completions` | Generate a shell completion script |
| `tokenchange update` | Check for updates or self-update |

Run `tokenchange <command> --help` for subcommands, filters, and request fields.

## Scripting

Commands print concise, human-readable output by default. Opt into JSON with `--json`, and add
`--compact` for one-line JSON:

```sh
tokenchange models list --json --compact | jq '.data[]'
tokenchange auth status --json | jq '{authenticated, base_url}'
tokenchange update --check --json --compact | jq -r '.status'
```

Failures use stable, category-specific exit codes (for example `4` for authentication, `5` for a
missing resource, `6` for rate limiting), so scripts can branch on the kind of error. See the
[exit codes reference](docs/usage.md#exit-codes) for the full list.

## Documentation

**[Read the complete CLI guide →](docs/usage.md)**

All commands, global options, authentication precedence, configuration, scripting examples,
pagination, and mutation behavior live there.

## Contributing

Built in Rust. Contributions, bug reports, and ideas are welcome. See
[CONTRIBUTING.md](CONTRIBUTING.md) to get started and [SECURITY.md](SECURITY.md) for responsible
vulnerability disclosure.

## License

Open source under the [MIT License](LICENSE).
