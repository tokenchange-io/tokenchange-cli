# TokenChange CLI

`tokenchange` is an open-source command-line interface for the public
[TokenChange REST API](https://docs.tokenchange.io/api-reference/introduction). It covers the
catalog, inference-key, usage, billing, and provider management operations while preserving API
responses as JSON.

Model inference is a separate OpenAI-compatible API and is intentionally outside this CLI's scope.

## Install

With a Rust toolchain installed, build and install from this repository:

```sh
cargo install --path .
tokenchange --version
```

## Authenticate

Create an API token in the TokenChange dashboard under **Account** > **API tokens**. Grant it only
the scopes your commands need.

```sh
export TOKENCHANGE_API_TOKEN='tcg_...'
tokenchange billing balance
```

API tokens begin with `tcg_` and call the management API. Inference keys begin with `ask_` and
cannot authenticate this CLI. The optional `--api-token` argument is available, but the environment
variable is preferred because command arguments may be visible to other local processes and shell
history.

The CLI does not save tokens to disk. Set `TOKENCHANGE_BASE_URL` or pass `--base-url` to use a
different API host; the default is `https://api.tokenchange.io`.

## Commands

Run `tokenchange <group> --help` for arguments, filters, and request fields.

| Command | REST operation |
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

The unauthenticated `/healthz` and `/v1/openapi.json` infrastructure endpoints are not management
commands.

For provider create and update, pass the upstream credential through
`TOKENCHANGE_PROVIDER_BEARER_TOKEN` rather than putting it in shell history. Provider endpoint
updates fully replace the editable configuration. Supply every required URL, pricing, and slot
value. Its optional model name, context window, quantization, and capabilities reset or clear when
omitted. Only the upstream bearer token is preserved when omitted.

When creating an inference key without `--scope`, supplying `--endpoint-id` selects the `endpoints`
scope. Otherwise the key uses the `all` scope.

## Output and scripting

Responses are pretty-printed JSON on standard output. Use `--compact` for one-line JSON, and pipe to
`jq` for selection:

```sh
tokenchange models list --compact | jq '.data[]'
```

Errors go to standard error and produce a nonzero exit status. API error codes, request IDs, and
`Retry-After` values are included when the server supplies them. Commands with no response body,
such as a successful endpoint deletion, produce no output.

List commands accept `--limit 1..100` and `--cursor <CURSOR>` where supported by the API. Pass the
returned `next_cursor` to retrieve the next page.

## Mutations and retries

All `POST` mutations accept the gateway's optional idempotency key:

```sh
tokenchange keys create \
  --name 'deploy pipeline' \
  --idempotency-key 'deploy-pipeline-2026-12-13'
```

Reuse the same key and identical input when retrying a mutation. Never reuse a key for a different
request. API responses containing newly created inference-key secrets are not replayable by the
gateway; save the secret from the original response.

Set `--request-id <ID>` to correlate a command with gateway logs and support requests. The default
request timeout is 35 seconds and can be changed with `--timeout <SECONDS>`.

## Development

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines and [SECURITY.md](SECURITY.md) for
private vulnerability reporting.

## License

MIT. See [LICENSE](LICENSE).
