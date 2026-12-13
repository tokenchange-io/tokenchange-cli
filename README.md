# TokenChange CLI

**The TokenChange platform, at your terminal.**

[![CI](https://github.com/tokenchange-io/tokenchange-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/tokenchange-io/tokenchange-cli/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Explore models, manage inference keys, track usage and billing, and operate provider resources—all
from one fast, native CLI. Secure by default and built for both humans and automation.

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

## Why TokenChange CLI?

- **Secure by default.** OS keychain storage, no-echo login, and environment overrides.
- **Human first.** Concise, resource-specific output with copyable IDs, credits shown as credits, and opt-in JSON for scripts.
- **Automation-ready.** Compact JSON, stable exit codes, request IDs, and idempotent mutations.
- **Safe by default.** Destructive commands confirm before running and support `--yes`.
- **Cross-platform.** Native builds for Linux, macOS, and Windows, with shell completions.
- **Easy to update.** Check for releases or self-update with `tokenchange update`.

```sh
tokenchange models list --json --compact | jq '.data[]'
tokenchange update --check
```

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
