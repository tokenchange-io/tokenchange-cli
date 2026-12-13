use reqwest::Method;
use serde_json::Value;

use super::segment;
use crate::cli::models::{ModelEndpointsCommand, ModelsCommand};
use crate::client::{ApiClient, RequestOptions};
use crate::error::Error;

pub async fn run(
    client: &ApiClient,
    options: RequestOptions<'_>,
    command: &ModelsCommand,
) -> Result<Option<Value>, Error> {
    match command {
        ModelsCommand::List(args) => {
            let query = args
                .capability
                .as_ref()
                .map(|capability| vec![("capability".into(), capability.clone())])
                .unwrap_or_default();
            client
                .request(Method::GET, "/v1/models", &query, None, options)
                .await
        }
        ModelsCommand::Get(args) => {
            client
                .request(
                    Method::GET,
                    &format!("/v1/models/{}", segment(&args.id)),
                    &[],
                    None,
                    options,
                )
                .await
        }
        ModelsCommand::Endpoints { command } => match command {
            ModelEndpointsCommand::List(args) => {
                let mut query = args.page.query();
                if let Some(sort) = args.sort {
                    query.push(("sort".into(), sort.as_str().into()));
                }
                if let Some(order) = args.order {
                    query.push(("order".into(), order.as_str().into()));
                }
                if let Some(capability) = &args.capability {
                    query.push(("capability".into(), capability.clone()));
                }
                if let Some(quantization) = &args.quantization {
                    query.push(("quantization".into(), quantization.clone()));
                }
                if let Some(throughput) = args.min_output_tokens_per_sec {
                    query.push(("min_output_tokens_per_sec".into(), throughput.to_string()));
                }
                client
                    .request(
                        Method::GET,
                        &format!("/v1/models/{}/endpoints", segment(&args.model_id)),
                        &query,
                        None,
                        options,
                    )
                    .await
            }
            ModelEndpointsCommand::Get(args) => {
                client
                    .request(
                        Method::GET,
                        &format!("/v1/endpoints/{}", segment(&args.id)),
                        &[],
                        None,
                        options,
                    )
                    .await
            }
        },
    }
}
