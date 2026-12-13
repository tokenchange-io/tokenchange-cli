# Contributing

Thank you for contributing to the TokenChange CLI.

## Development

Install a current stable Rust toolchain, then run:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Keep the CLI aligned with the public REST API at
<https://api.tokenchange.io/v1/openapi.json>. Add or update tests whenever you change a command,
request, or error behavior. Do not add commands for private or administrative APIs.

## Commits and pull requests

Use small, focused changes. Explain user-visible behavior in the pull request description and update
`README.md` and `CHANGELOG.md` when needed. Never include API tokens, inference keys, or other
credentials in tests, logs, issues, or pull requests.

## Reporting security issues

Do not open a public issue for a suspected vulnerability. Follow `SECURITY.md` instead.
