# Contributing

Thank you for contributing to the TokenChange CLI.

## Development

Install Rust 1.100 or newer. The repository's `rust-toolchain.toml` selects the pinned toolchain,
then run:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Keep resource commands aligned with the public API document at
<https://api.tokenchange.io/v1/openapi.json>. Add or update tests whenever you change a command,
request, or error behavior. Document user-facing commands in `docs/usage.md`. Do not add commands
for private or administrative APIs.

## Commits and pull requests

Use small, focused changes. Explain user-visible behavior in the pull request description and update
`README.md` and `CHANGELOG.md` when needed. Never include API tokens, inference keys, or other
credentials in tests, logs, issues, or pull requests.

## Releases

Pushing a `vX.Y.Z` tag creates a GitHub release, builds binary archives, and then publishes the
crate to crates.io. The repository must have a `CARGO_REGISTRY_TOKEN` Actions secret containing a
crates.io token with permission to publish `tokenchange-cli`. Regular CI verifies the package with
`cargo package --locked` before release.

## Reporting security issues

Do not open a public issue for a suspected vulnerability. Follow `SECURITY.md` instead.
