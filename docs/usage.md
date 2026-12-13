# TokenChange CLI usage

Run `tokenchange --help` for a command summary or `tokenchange <group> --help` for arguments,
filters, and request fields.

## Installation and updates

Install the published crate (the executable is named `tokenchange`):

```sh
cargo install tokenchange-cli
```

Download a prebuilt archive for your platform from
[GitHub Releases](https://github.com/tokenchange-io/tokenchange-cli/releases), extract it, and place
`tokenchange` (or `tokenchange.exe`) on your `PATH`.

Check for an update, or self-update to the latest compatible GitHub release:

```sh
tokenchange update --check
tokenchange update
```

Update results have an `update_available`, `updated`, or `up_to_date` status. The updater
selects the archive for the current operating system and architecture, verifies the release digest
when GitHub provides one, and replaces the running executable. It does not elevate privileges, so
the executable's directory must be writable. `GH_TOKEN` or `GITHUB_TOKEN` can be set when GitHub API
rate limits are a problem or when releases are in a private repository.

If installed through Cargo, `cargo install tokenchange-cli --force` is also supported and keeps the
update managed by Cargo.

## Authentication

Create an API token in the TokenChange dashboard under **Account** > **API tokens**. Grant only the
scopes your commands need. API tokens begin with `tcg_`; inference keys begin with `ask_` and cannot
be used as API tokens.

### Log in

```sh
tokenchange auth login
```

The command prompts for the token without echoing it, then verifies the login with `GET /v1/me`.
Only after a successful identity response does it store the token and its normalized base URL in
the OS keychain. A failed check reports that login did not succeed and leaves the saved login
unchanged. Successful output includes the returned `user_id`, `token_id`, and `scopes`, never the
token.

The keychain backends are:

- macOS Keychain
- Windows Credential Manager
- A Secret Service keyring on Linux and other supported Unix systems

On Linux, a running Secret Service such as GNOME Keyring or KWallet is required. There is no
plaintext-file fallback. Noninteractive login is possible through the environment:

```sh
TOKENCHANGE_API_TOKEN='tcg_...' tokenchange auth login
```

Avoid `tokenchange --api-token 'tcg_...' auth login` on shared systems because command arguments can
be visible in shell history and process listings.

### Credential precedence

Authenticated commands resolve credentials in this order:

1. `--api-token <TOKEN>`
2. `TOKENCHANGE_API_TOKEN`
3. The OS keychain entry for the selected base URL

If none is available, the command explains how to log in. The token itself is never printed.

### Switch contexts

Each successful login saves its base URL as the active context, so subsequent commands use the same
environment without repeating `--base-url`. To return to another previously saved login:

```sh
tokenchange auth switch https://api.tokenchange.io
tokenchange billing balance
```

Switching requires an existing keychain token for that base URL and does not change or reveal it.
Use `tokenchange --base-url <URL> auth login` to create a login for a new context. Explicit base-URL
overrides affect one invocation without changing the active context.

### Inspect the current context

```sh
tokenchange auth status
```

Status prints the effective base URL, whether non-empty credentials are available, their source,
and whether command-line or environment overrides are active. It reads local state only and never
prints the token. A stored or overridden credential is not validated until a server request runs.

Use `tokenchange --json --compact auth status | jq -r '.base_url'` for scripting.

### List saved contexts

```sh
tokenchange auth contexts
```

Contexts lists every base URL with a saved login and marks the active one. It reads local state
only and never prints tokens. Use it to discover which URL to pass to `auth switch`.

### Log out

```sh
tokenchange auth logout
```

Logout deletes only the keychain entry for the selected base URL and reports whether an entry was
removed. If that context is active, its saved active-URL entry is also cleared and later commands
return to the production default. Other saved contexts are preserved. Logout cannot unset
`TOKENCHANGE_API_TOKEN`; an environment or command-line override remains active after logout until
you remove it yourself.

## Base URL overrides

The default base URL is `https://api.tokenchange.io`. Override it for staging, local development, or
an internal deployment:

```sh
TOKENCHANGE_BASE_URL='https://staging-api.tokenchange.io' tokenchange models list
tokenchange --base-url 'http://localhost:8080' billing balance
```

Base URLs are selected in this order:

1. `--base-url <URL>`
2. `TOKENCHANGE_BASE_URL`
3. The active context saved by the last successful `auth login` or `auth switch`
4. The production default, `https://api.tokenchange.io`

`--base-url` takes precedence over `TOKENCHANGE_BASE_URL`. HTTP and HTTPS URLs are supported; an
optional base path is preserved. URLs containing user information, a query, or a fragment are
rejected.

Keychain credentials are scoped to the normalized base URL, including its path. Log in separately
for each environment and use `auth switch` to change the active one. This prevents a credential
saved for one server from silently being sent to another.

## Global options

Global options can appear before or after subcommands:

| Option | Environment variable | Description |
| --- | --- | --- |
| `--api-token <TOKEN>` | `TOKENCHANGE_API_TOKEN` | Override the keychain token |
| `--base-url <URL>` | `TOKENCHANGE_BASE_URL` | Override the active context for one invocation |
| `--timeout <SECONDS>` | — | Request timeout, from 1 to 300 seconds (default: 35) |
| `--request-id <ID>` | — | Send an `X-Request-Id` for support and log correlation |
| `--json` | — | Emit JSON for scripting instead of human-readable output |
| `--compact` | — | Emit one-line JSON instead of pretty JSON; requires `--json` |
| `--version` | — | Print the CLI version |
| `--help` | — | Print contextual help |

A `--yes` flag is available on the destructive `keys revoke` and `provider endpoints delete`
commands to skip the confirmation prompt.

## Local commands

| Command | Description |
| --- | --- |
| `tokenchange auth login` | Verify identity and save an API token, then activate its base URL |
| `tokenchange auth status` | Show the effective context and credential availability |
| `tokenchange auth contexts` | List saved base-URL contexts and mark the active one |
| `tokenchange auth switch <BASE_URL>` | Activate a previously saved base-URL login |
| `tokenchange auth logout` | Delete the keychain token for the selected base URL |
| `tokenchange update --check` | Check GitHub Releases without installing |
| `tokenchange update` | Download and install the latest available update |
| `tokenchange completions <SHELL>` | Print a shell completion script |

`auth status`, `auth switch`, and `auth logout` manage or inspect local keychain entries. `auth
login` additionally makes an authenticated identity request to verify the supplied token. `update`
uses the release service. All auth commands use the selected base URL to choose a keychain entry.

## Resource commands

| Command | Operation |
| --- | --- |
| `tokenchange models list` | `GET /v1/models` |
| `tokenchange models get <MODEL_ID>` | `GET /v1/models/{id}` |
| `tokenchange models endpoints list <MODEL_ID>` | `GET /v1/models/{id}/endpoints` |
| `tokenchange models endpoints get <ENDPOINT_ID>` | `GET /v1/endpoints/{id}` |
| `tokenchange keys list` | `GET /v1/keys` |
| `tokenchange keys get <KEY_ID>` | `GET /v1/keys/{id}` |
| `tokenchange keys create` | `POST /v1/keys` |
| `tokenchange keys rotate <KEY_ID>` | `POST /v1/keys/{id}/rotate` |
| `tokenchange keys revoke <KEY_ID>` | `POST /v1/keys/{id}/revoke` |
| `tokenchange usage summary` | `GET /v1/usage/summary` |
| `tokenchange usage series` | `GET /v1/usage/series` |
| `tokenchange billing balance` | `GET /v1/balance` |
| `tokenchange billing transactions` | `GET /v1/transactions` |
| `tokenchange provider account` | `GET /v1/provider` |
| `tokenchange provider endpoints list` | `GET /v1/provider/endpoints` |
| `tokenchange provider endpoints get <ENDPOINT_ID>` | `GET /v1/provider/endpoints/{id}` |
| `tokenchange provider endpoints create` | `POST /v1/provider/endpoints` |
| `tokenchange provider endpoints update <ENDPOINT_ID>` | `PUT /v1/provider/endpoints/{id}` |
| `tokenchange provider endpoints delete <ENDPOINT_ID>` | `DELETE /v1/provider/endpoints/{id}` |
| `tokenchange provider endpoints pause <ENDPOINT_ID>` | `POST /v1/provider/endpoints/{id}/pause` |
| `tokenchange provider endpoints resume <ENDPOINT_ID>` | `POST /v1/provider/endpoints/{id}/resume` |
| `tokenchange provider endpoints withdraw-price-change <ENDPOINT_ID>` | `POST /v1/provider/endpoints/{id}/price-change/withdraw` |
| `tokenchange provider endpoints validations <ENDPOINT_ID>` | `GET /v1/provider/endpoints/{id}/validations` |
| `tokenchange provider earnings` | `GET /v1/provider/earnings` |

The unauthenticated `/healthz` and `/v1/openapi.json` infrastructure endpoints do not have dedicated
commands.

### Models

Filter the catalog by capabilities, quantization, throughput, sorting, and pagination. For example:

```sh
tokenchange models list --capability tools
tokenchange models endpoints list anthropic/claude-sonnet \
  --sort throughput --order desc --min-output-tokens-per-sec 42.5
```

### Inference keys

Create and manage inference keys:

```sh
tokenchange keys create --name 'deploy pipeline' --scope all
tokenchange keys create --name 'endpoint key' --endpoint-id <ENDPOINT_ID>
tokenchange keys rotate <KEY_ID>
tokenchange keys revoke <KEY_ID>
```

When creating a key without `--scope`, supplying `--endpoint-id` selects the `endpoints` scope.
Otherwise the key uses the `all` scope. The `all` scope cannot be combined with endpoint IDs, and the
`endpoints` scope requires at least one endpoint ID. Key secrets are returned only by create and
rotate; save them from the original successful response.

`keys revoke` is irreversible and prompts for confirmation. Pass `--yes` to skip the prompt. Without
`--yes`, the command refuses to run when standard input is not an interactive terminal, so scripts
must opt in explicitly.

### Usage and billing

```sh
tokenchange usage summary --range 24h
tokenchange usage series --range 30d --granularity day
tokenchange billing balance
tokenchange billing transactions --limit 25 --kind spend
```

Use `tokenchange usage summary --help`, `series --help`, and `billing transactions --help` for the
accepted ranges, intervals, filters, and formats.

### Provider resources

List the account, provider endpoints, validations, and earnings. Create and update commands expose
upstream URL, model, pricing, slot, context, quantization, and capability fields:

```sh
TOKENCHANGE_PROVIDER_BEARER_TOKEN='upstream-secret' \
  tokenchange provider endpoints create \
  --model-id <MODEL_ID> \
  --url 'https://provider.example.com/v1' \
  --input-per-million '.5' \
  --output-per-million '2.25' \
  --cached-per-million '.1' \
  --slots 8
```

Pass the upstream credential through `TOKENCHANGE_PROVIDER_BEARER_TOKEN` rather than putting it in
shell history. Provider endpoint updates fully replace the editable configuration. Supply every
required URL, pricing, and slot value. Optional model name, context window, quantization, and
capabilities reset or clear when omitted. Only the upstream bearer token is preserved when omitted.

`provider endpoints delete` soft-retires an endpoint and prompts for confirmation. Pass `--yes` to
skip the prompt; without it the command refuses to run outside an interactive terminal.

## Output and scripting

By default, resource responses and local command results are concise and human-readable. Lists use
intentional, resource-specific columns. Resource details and authentication results use labelled
fields instead of tables. Descriptions and secondary metadata are omitted from normal output, and
IDs, URLs, and secrets stay on a single line for easy copying. Monetary microcredit fields, such as
balances, transaction amounts, and provider earnings, are shown as whole credits in human output;
the exact integer microcredit values remain available through `--json`. Use `--json` to access every
response field. Commands with no response body, such as successful endpoint deletion, produce no
output.

For scripts, opt into JSON with `--json`. Pretty JSON is the default JSON format; add `--compact`
for one-line JSON:

```sh
tokenchange models list --json --compact | jq '.data[]'
tokenchange update --check --json --compact | jq -r '.status'
tokenchange auth status --json | jq '{authenticated, base_url}'
```

`--compact` without `--json` is rejected so human-readable mode is never compressed accidentally.
Errors go to standard error and produce a nonzero exit status. Server error codes, request IDs, and
`Retry-After` values are included when supplied.

### Exit codes

Failures use stable exit codes so scripts can branch on the kind of error:

| Code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | A general failure that does not fit a more specific category |
| `2` | Invalid usage or configuration, including a missing or empty token |
| `3` | A destructive confirmation was declined or could not be read |
| `4` | Authentication or authorization was rejected (HTTP 401 or 403) |
| `5` | The requested resource was not found (HTTP 404) |
| `6` | The request was rate limited (HTTP 429) |
| `7` | A network or transport failure before a response was received |
| `8` | The server reported an error (HTTP 5xx) |

List commands accept `--limit 1..100` and `--cursor <CURSOR>` where supported. Pass the returned
`next_cursor` to retrieve the next page:

```sh
tokenchange keys list --limit 50
tokenchange keys list --limit 50 --cursor '<NEXT_CURSOR>'
```

## Mutations, request IDs, and retries

All `POST` mutations accept an optional idempotency key:

```sh
tokenchange keys create \
  --name 'deploy pipeline' \
  --idempotency-key 'deploy-pipeline-2026-12-13'
```

Reuse the same key only with identical input when retrying a mutation. Never reuse a key for a
different request. Responses containing newly created inference-key secrets are not replayable by
the gateway; save the secret from the original response.

Set `--request-id <ID>` to correlate a command with gateway logs and support requests. The default
request timeout is 35 seconds and can be changed with `--timeout <SECONDS>`.

## Shell completions

Generate a completion script for your shell and load it from your shell configuration:

```sh
# Bash
tokenchange completions bash > ~/.local/share/bash-completion/completions/tokenchange

# Zsh (ensure the directory is on your $fpath)
tokenchange completions zsh > ~/.zfunc/_tokenchange

# Fish
tokenchange completions fish > ~/.config/fish/completions/tokenchange.fish

# PowerShell (add to your profile)
tokenchange completions powershell | Out-String | Invoke-Expression
```

Supported shells are `bash`, `zsh`, `fish`, `powershell`, and `elvish`. Regenerate the script after
upgrading the CLI so new commands and flags complete correctly.
