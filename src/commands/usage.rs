use reqwest::Method;
use serde_json::Value;

use crate::cli::usage::UsageCommand;
use crate::client::{ApiClient, RequestOptions};
use crate::error::Error;

pub async fn run(
    client: &ApiClient,
    options: RequestOptions<'_>,
    command: &UsageCommand,
) -> Result<Option<Value>, Error> {
    match command {
        UsageCommand::Summary(args) => {
            client
                .request(
                    Method::GET,
                    "/v1/usage/summary",
                    &args.query(),
                    None,
                    options,
                )
                .await
        }
        UsageCommand::Series(args) => {
            client
                .request(
                    Method::GET,
                    "/v1/usage/series",
                    &args.query(),
                    None,
                    options,
                )
                .await
        }
    }
}
