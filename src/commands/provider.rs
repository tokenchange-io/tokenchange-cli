use reqwest::Method;
use serde_json::Value;

use super::{confirm, segment};
use crate::cli::provider::{ProviderCommand, ProviderEndpointsCommand};
use crate::client::{ApiClient, RequestOptions};
use crate::error::Error;

pub async fn run(
    client: &ApiClient,
    options: RequestOptions<'_>,
    command: &ProviderCommand,
) -> Result<Option<Value>, Error> {
    match command {
        ProviderCommand::Account => {
            client
                .request(Method::GET, "/v1/provider", &[], None, options)
                .await
        }
        ProviderCommand::Earnings(args) => {
            let query = args
                .days
                .map_or_default(|days| vec![("days".into(), days.to_string())]);
            client
                .request(Method::GET, "/v1/provider/earnings", &query, None, options)
                .await
        }
        ProviderCommand::Endpoints { command } => run_endpoint(client, options, command).await,
    }
}

async fn run_endpoint(
    client: &ApiClient,
    options: RequestOptions<'_>,
    command: &ProviderEndpointsCommand,
) -> Result<Option<Value>, Error> {
    match command {
        ProviderEndpointsCommand::List(args) => {
            client
                .request(
                    Method::GET,
                    "/v1/provider/endpoints",
                    &args.query(),
                    None,
                    options,
                )
                .await
        }
        ProviderEndpointsCommand::Get(args) => {
            endpoint_request(client, options, Method::GET, &args.endpoint_id, "").await
        }
        ProviderEndpointsCommand::Create(args) => {
            validate_capabilities(args.options.capability.len())?;
            client
                .request(
                    Method::POST,
                    "/v1/provider/endpoints",
                    &[],
                    Some(serde_json::to_value(args.body())?),
                    args.idempotency.options(options),
                )
                .await
        }
        ProviderEndpointsCommand::Update(args) => {
            validate_capabilities(args.options.capability.len())?;
            client
                .request(
                    Method::PUT,
                    &format!("/v1/provider/endpoints/{}", segment(&args.endpoint_id)),
                    &[],
                    Some(serde_json::to_value(args.body())?),
                    options,
                )
                .await
        }
        ProviderEndpointsCommand::Delete(args) => {
            confirm::require(
                &format!("Soft-retire endpoint {}?", args.endpoint.endpoint_id),
                args.confirm.yes,
            )?;
            endpoint_request(
                client,
                options,
                Method::DELETE,
                &args.endpoint.endpoint_id,
                "",
            )
            .await
        }
        ProviderEndpointsCommand::Pause(args) => {
            endpoint_request(
                client,
                args.idempotency.options(options),
                Method::POST,
                &args.endpoint.endpoint_id,
                "/pause",
            )
            .await
        }
        ProviderEndpointsCommand::Resume(args) => {
            endpoint_request(
                client,
                args.idempotency.options(options),
                Method::POST,
                &args.endpoint.endpoint_id,
                "/resume",
            )
            .await
        }
        ProviderEndpointsCommand::WithdrawPriceChange(args) => {
            endpoint_request(
                client,
                args.idempotency.options(options),
                Method::POST,
                &args.endpoint.endpoint_id,
                "/price-change/withdraw",
            )
            .await
        }
        ProviderEndpointsCommand::Validations(args) => {
            client
                .request(
                    Method::GET,
                    &format!(
                        "/v1/provider/endpoints/{}/validations",
                        segment(&args.endpoint_id)
                    ),
                    &args.query(),
                    None,
                    options,
                )
                .await
        }
    }
}

async fn endpoint_request(
    client: &ApiClient,
    options: RequestOptions<'_>,
    method: Method,
    endpoint_id: &str,
    suffix: &str,
) -> Result<Option<Value>, Error> {
    client
        .request(
            method,
            &format!("/v1/provider/endpoints/{}{suffix}", segment(endpoint_id)),
            &[],
            None,
            options,
        )
        .await
}

fn validate_capabilities(count: usize) -> Result<(), Error> {
    if count > 32 {
        Err(Error::Config(
            "an endpoint cannot have more than 32 capabilities".into(),
        ))
    } else {
        Ok(())
    }
}
