use reqwest::Method;
use serde_json::Value;

use crate::cli::billing::BillingCommand;
use crate::client::{ApiClient, RequestOptions};
use crate::error::Error;

pub async fn run(
    client: &ApiClient,
    options: RequestOptions<'_>,
    command: &BillingCommand,
) -> Result<Option<Value>, Error> {
    match command {
        BillingCommand::Balance => {
            client
                .request(Method::GET, "/v1/balance", &[], None, options)
                .await
        }
        BillingCommand::Transactions(args) => {
            client
                .request(
                    Method::GET,
                    "/v1/transactions",
                    &args.query(),
                    None,
                    options,
                )
                .await
        }
    }
}
