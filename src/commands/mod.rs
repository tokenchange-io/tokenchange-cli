mod billing;
mod keys;
mod models;
mod provider;
mod usage;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;

use crate::cli::{Cli, Command};
use crate::client::ApiClient;
use crate::error::Error;

const PATH_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

fn segment(value: &str) -> String {
    utf8_percent_encode(value, PATH_SEGMENT).to_string()
}

/// Execute a parsed command.
///
/// # Errors
///
/// Returns configuration, transport, JSON, or server errors raised by the selected operation.
pub async fn run(cli: Cli) -> Result<Option<Value>, Error> {
    let api_token = cli.api_token.clone().ok_or_else(|| {
        Error::Config(
            "an API token is required; set TOKENCHANGE_API_TOKEN or pass --api-token".into(),
        )
    })?;
    let client = ApiClient::new(&cli.base_url, api_token, cli.timeout)?;
    let options = cli.request_options();

    match &cli.command {
        Command::Models { command } => models::run(&client, options, command).await,
        Command::Keys { command } => keys::run(&client, options, command).await,
        Command::Usage { command } => usage::run(&client, options, command).await,
        Command::Billing { command } => billing::run(&client, options, command).await,
        Command::Provider { command } => provider::run(&client, options, command).await,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resource_identifiers_are_path_encoded() {
        assert_eq!(super::segment("model/one two"), "model%2Fone%20two");
    }
}
