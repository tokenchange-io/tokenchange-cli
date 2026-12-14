use reqwest::Method;
use serde_json::Value;

use super::{confirm, segment};
use crate::cli::keys::KeysCommand;
use crate::client::{ApiClient, RequestOptions};
use crate::error::Error;

pub async fn run(
    client: &ApiClient,
    options: RequestOptions<'_>,
    command: &KeysCommand,
) -> Result<Option<Value>, Error> {
    match command {
        KeysCommand::List(page) => {
            client
                .request(Method::GET, "/v1/keys", &page.query(), None, options)
                .await
        }
        KeysCommand::Get(args) => key_request(client, options, Method::GET, &args.key_id, "").await,
        KeysCommand::Create(args) => {
            if args.endpoint_id.len() > 100 {
                return Err(Error::Config(
                    "an inference key cannot have more than 100 endpoint IDs".into(),
                ));
            }
            if args
                .scope
                .is_some_and(|scope| matches!(scope, crate::cli::keys::KeyScope::All))
                && !args.endpoint_id.is_empty()
            {
                return Err(Error::Config(
                    "--scope all cannot be combined with --endpoint-id".into(),
                ));
            }
            if args
                .scope
                .is_some_and(|scope| matches!(scope, crate::cli::keys::KeyScope::Endpoints))
                && args.endpoint_id.is_empty()
            {
                return Err(Error::Config(
                    "--scope endpoints requires at least one --endpoint-id".into(),
                ));
            }
            client
                .request(
                    Method::POST,
                    "/v1/keys",
                    &[],
                    Some(serde_json::to_value(args.body())?),
                    args.idempotency.options(options),
                )
                .await
        }
        KeysCommand::Rotate(args) => {
            confirm::require(
                &format!(
                    "Rotate inference key {}? The current secret will stop working immediately.",
                    args.key.key_id
                ),
                args.confirm.yes,
            )?;
            key_request(
                client,
                args.idempotency.options(options),
                Method::POST,
                &args.key.key_id,
                "/rotate",
            )
            .await
        }
        KeysCommand::Revoke(args) => {
            confirm::require(
                &format!(
                    "Permanently revoke inference key {}? This cannot be undone.",
                    args.key.key_id
                ),
                args.confirm.yes,
            )?;
            key_request(
                client,
                args.idempotency.options(options),
                Method::POST,
                &args.key.key_id,
                "/revoke",
            )
            .await
        }
    }
}

async fn key_request(
    client: &ApiClient,
    options: RequestOptions<'_>,
    method: Method,
    key_id: &str,
    suffix: &str,
) -> Result<Option<Value>, Error> {
    client
        .request(
            method,
            &format!("/v1/keys/{}{suffix}", segment(key_id)),
            &[],
            None,
            options,
        )
        .await
}
