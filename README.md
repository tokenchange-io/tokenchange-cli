# TokenChange CLI

`tokenchange` is the open-source command-line tool for TokenChange. Authenticate securely, manage
models, inference keys, usage, billing, and provider resources, and use JSON output in scripts.

## Install

Install from [crates.io](https://crates.io/crates/tokenchange-cli):

```sh
cargo install tokenchange-cli
tokenchange --version
```

Prebuilt executables for Linux, macOS, and Windows are available from
[GitHub Releases](https://github.com/tokenchange-io/tokenchange-cli/releases/latest). To build this
repository instead, run `cargo install --path .` with Rust 1.100 or newer.

## Get started

Create an API token in the TokenChange dashboard under **Account** > **API tokens**, then log in:

```sh
tokenchange auth login
tokenchange models list
```

Login prompts without echoing the token and saves it in your operating system's keychain. Use
`tokenchange auth logout` to remove it. `TOKENCHANGE_API_TOKEN` or `--api-token` overrides the saved
credential for a single invocation.

For a staging server or another internal deployment, set `TOKENCHANGE_BASE_URL` or pass
`--base-url`. Credentials are stored separately for each base URL.

```sh
tokenchange --base-url https://staging-api.tokenchange.io auth login
tokenchange --base-url https://staging-api.tokenchange.io billing balance
```

**See [docs/usage.md](docs/usage.md) for all commands, global options, authentication precedence,
base-URL overrides, output controls, pagination, and mutation options.**

## Updates

```sh
tokenchange update --check  # Check GitHub Releases without installing
tokenchange update          # Download and install a newer release
```

Self-update requires write access to the running executable. Cargo-installed users can alternatively
run `cargo install tokenchange-cli --force`.

## Development

The repository pins Rust 1.100 in `rust-toolchain.toml`.

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines and [SECURITY.md](SECURITY.md) for
private vulnerability reporting.

## License

MIT. See [LICENSE](LICENSE).
