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

When the selected context has a CLI-provisioned launcher inference key, logout first revokes that
exact key through the management API using its stored key ID. A key already missing remotely is
accepted as revoked. Only then does logout delete the inference secret and management token from
the OS keychain and report whether a management entry was removed. The operator-created management
token itself is never revoked by `auth logout`.

If remote revocation cannot be completed, logout fails and leaves both local credentials unchanged
so you can reauthenticate or retry. Pass `--force` to remove local credentials anyway when remote
revocation is impossible (for example, if the management token expired or the server is no longer
reachable). Contexts without a stored launcher key require no network call.
If the context is active, its saved active-URL entry is cleared after revocation and later commands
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

`--base-url` takes precedence over `TOKENCHANGE_BASE_URL`. HTTPS URLs are supported for any host,
and HTTP URLs are supported for loopback hosts (`localhost`, `127.0.0.1`, `::1`). An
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

A `--yes` flag is available on the disruptive `keys rotate`, `keys revoke`, and
`provider endpoints delete` commands to skip the confirmation prompt.

## Local commands

| Command | Description |
| --- | --- |
| `tokenchange auth login` | Verify identity and save an API token, then activate its base URL |
| `tokenchange auth status` | Show the effective context and credential availability |
| `tokenchange auth contexts` | List saved base-URL contexts and mark the active one |
| `tokenchange auth switch <BASE_URL>` | Activate a previously saved base-URL login |
| `tokenchange auth logout` | Revoke the CLI-provisioned launcher key and delete local credentials |
| `tokenchange update --check` | Check GitHub Releases without installing |
| `tokenchange update` | Download and install the latest available update |
| `tokenchange launch <AGENT>` | Launch a coding agent with session-only inference configuration |
| `tokenchange completions <SHELL>` | Print a shell completion script |

`auth status` and `auth switch` manage or inspect local keychain entries. `auth login` additionally
makes an authenticated identity request to verify the supplied token. `auth logout` also makes a
revocation request when the selected context contains a CLI-provisioned launcher key. `update` uses
the release service. All auth commands use the selected base URL to choose a keychain entry.

## Coding agent launches

`launch` starts an installed coding agent with TokenChange configuration scoped to that child
process. It does not edit Claude, Codex, OpenCode, Aider, or shell configuration files, so running
the agent normally in another terminal is unaffected.

Log in with a management API token that has `keys:write`, then install the agent on your `PATH`.
Launch uses that permission only when it needs to create an inference key; an existing `ask_` key
can also be supplied explicitly:

```sh
tokenchange auth login
tokenchange launch claude
tokenchange launch codex
tokenchange launch opencode
tokenchange launch aider
```

Every launch reads `GET /v1/models` with that inference key. If `--model` is omitted, the session
starts with the first model returned by the API. When supplied, `--model` is only an optional
starting-model override and must name a model available to the key. Before starting the agent,
TokenChange reports the starting model, the number of available models, and the command for
switching models during the session:

| Agent | Available models and in-session switching |
| --- | --- |
| Claude Code | `/model` lists every returned model through a session-only `modelPicker` |
| Codex | `/model` lists every returned model through a session-only model catalog |
| OpenCode | `/models` lists every returned model in the TokenChange provider |
| Aider | `/model openai/<model-slug>` switches to any returned model |

Use `--model '<model-slug>'` before the agent name only when you want a different starting model.
Claude and Codex store their picker configuration in a temporary session directory, removed after
the child exits. No permanent model catalog is written.

Every launched agent assumes a 512K-token (`524288`) context window by default. Override it with
`--context-window <TOKENS>` before the agent name, using plain tokens or a binary `K` or `M` suffix
such as `256K` or `1M`; values must be positive token counts within the 32-bit unsigned range.
TokenChange applies the window through each harness's session-only configuration:

- Claude Code sets `CLAUDE_CODE_MAX_CONTEXT_TOKENS`.
- Codex sets `context_window` and `max_context_window` in its session model catalog and adds a
  `model_context_window` override.
- OpenCode sets `limit.context` on every model in the session provider overlay.
- Aider loads a temporary model-metadata file that sets `max_input_tokens` for each model.

```sh
tokenchange launch --context-window 256K claude
```

To supply an explicit inference key on PowerShell, set `$env:TOKENCHANGE_API_KEY = 'ask_...'` for
the current terminal; the launch command is otherwise identical. Linux, macOS, and
Windows use direct native process creation—no bash, WSL, or command-shell wrapper is required.

Use `--` before arguments intended for the agent. They are passed as separate arguments without
shell evaluation, preserving spaces and leading dashes:

```sh
tokenchange launch --model '<model-slug>' codex -- exec 'summarize this repository'
tokenchange launch --model '<model-slug>' claude -- --print 'explain this file'
tokenchange launch --model '<model-slug>' opencode -- run 'review this change'
```

The target configurations are:

| Target | Protocol and configuration mechanism |
| --- | --- |
| `claude` | Anthropic Messages at `/v1/messages`; process environment |
| `codex` | OpenAI Responses at `/v1/responses`; session-only `-c` provider overrides |
| `opencode` | OpenAI Chat Completions; `OPENCODE_CONFIG_CONTENT` overlay |
| `aider` | OpenAI Chat Completions; process environment and model selection |

OpenCode 2.x is required. It receives the current `providers` overlay and is started with
`--standalone` so its background service cannot discard launch-specific configuration. Codex and
Aider arguments follow their injected settings, allowing a later native agent option to take
precedence where the agent supports that behavior.

### Launch credentials and endpoints

Explicit inference credentials are optional. Set `TOKENCHANGE_API_KEY` or pass `--inference-key`
to use an existing `ask_` key for that invocation without storing it. Prefer the environment
variable so the secret is not visible in shell history or process listings.

Without an explicit key, launch loads the reusable inference key for the selected management
context from the OS keychain. The normal `/v1/models` discovery validates it as part of launch:

- A valid stored key is always reused. No management API calls or scope checks are needed.
- If the key is missing, or inference returns `401` because it was revoked or is otherwise invalid,
  launch resolves the management credential and checks `GET /v1/me` for `keys:write`.
- With that scope, launch creates an all-endpoints inference key named
  `tokenchange-launcher-key`, saves the secret in a separate per-context OS-keychain entry, and
  retries discovery. Later launches reuse that secret rather than creating another key.
- Transport errors and non-`401` responses do not trigger key creation. A token without
  `keys:write` receives an actionable error before any create request.

If no stored key can be used and management authentication is unavailable, run `tokenchange auth
login` with `keys:write`, or supply `TOKENCHANGE_API_KEY` explicitly. Logging out of a management
context first revokes its CLI-provisioned launcher key remotely, then removes its local management
and inference credentials. The management token itself is not revoked.

By default, the inference endpoint follows the same management context used for key selection.
`auth switch` therefore changes both the stored key and the server it is used with:

| Management context | Default inference endpoint |
| --- | --- |
| `https://api.tokenchange.io` | `https://inference.tokenchange.io` |
| `https://api.staging.tokenchange.io` or `https://staging-api.tokenchange.io` | `https://inference.staging.tokenchange.io` |

This prevents a staging key from being sent to production after `auth switch`. Custom management
hosts must set `TOKENCHANGE_INFERENCE_BASE_URL` or `--inference-base-url`; there is no automatic
production fallback for unknown contexts. An explicit inference URL always wins and may include an
optional `/v1` suffix. When overriding a known production or staging management context with a
different `--inference-base-url`, pass `--inference-key` or `TOKENCHANGE_API_KEY` explicitly so
keychain credentials for the management context are never sent to an unrelated inference service.

The management `TOKENCHANGE_API_TOKEN`, `TOKENCHANGE_BASE_URL`, and
`TOKENCHANGE_PROVIDER_BEARER_TOKEN` variables are removed from the
child environment so agent hooks and tools cannot accidentally inherit them.

Configuration overlays contain an environment reference such as `{env:TOKENCHANGE_API_KEY}`, never
the literal key. As with directly running a vendor CLI, the launched process and its descendants
can read their own environment, including the inference credential.

`launch` inherits the child's standard input, output, and error streams for interactive use.
TokenChange does not capture or reformat agent output, and rejects `--json` for this command. On
success or ordinary child failure, its exit status is propagated. A status outside the portable
0–255 range becomes 1, and a Unix signal exit is represented as 128 plus the signal number.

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
tokenchange models list --capability uncensored
tokenchange models endpoints list anthropic/claude-sonnet \
  --sort throughput --order desc --min-output-tokens-per-sec 42.5
```

Model tables include `has_free_endpoints` and `has_uncensored_endpoints` as **Free Endpoints** and
**Uncensored Endpoints**. These indicate that at least one publicly visible endpoint is free or
reports the `uncensored` capability. Use `--capability uncensored` to list matching models or filter
a model's endpoints.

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

`keys rotate` immediately invalidates the previous secret and `keys revoke` is irreversible; both
prompt for confirmation. Pass `--yes` to skip the prompt. Without `--yes`, these commands refuse to
run when standard input is not an interactive terminal, so scripts must opt in explicitly.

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
capabilities reset or clear when omitted. The upstream bearer token is preserved when omitted, even
if `TOKENCHANGE_PROVIDER_BEARER_TOKEN` is exported in the shell; pass `--bearer-token-from-env` (or
`--bearer-token`) on `update` to replace it explicitly.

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
