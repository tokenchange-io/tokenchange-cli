mod auth;
mod billing;
pub mod confirm;
mod keys;
mod models;
mod provider;
mod usage;

use std::io::{self, Write};

use clap::CommandFactory;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;

use crate::cli::{Cli, Command};
use crate::client::ApiClient;
use crate::error::Error;
use crate::{credentials, update};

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
/// Returns configuration, keychain, update, transport, JSON, or server errors.
pub async fn run(cli: Cli) -> Result<Option<Value>, Error> {
    let options = cli.request_options();
    match &cli.command {
        Command::Auth { command } => {
            return auth::run(
                command,
                cli.base_url.as_deref(),
                cli.api_token.as_deref(),
                cli.timeout,
                options,
            )
            .await
            .map(Some);
        }
        Command::Update { check } => return update::run(*check).map(Some),
        Command::Completions { shell } => return completions(*shell).map(|()| None),
        _ => {}
    }

    let resolved = credentials::resolve(cli.api_token.clone(), cli.base_url.as_deref())?;
    let client = ApiClient::new(&resolved.base_url, resolved.token, cli.timeout)?;

    match &cli.command {
        Command::Models { command } => models::run(&client, options, command).await,
        Command::Keys { command } => keys::run(&client, options, command).await,
        Command::Usage { command } => usage::run(&client, options, command).await,
        Command::Billing { command } => billing::run(&client, options, command).await,
        Command::Provider { command } => provider::run(&client, options, command).await,
        Command::Auth { .. } | Command::Update { .. } | Command::Completions { .. } => {
            unreachable!("local commands returned before API client creation")
        }
    }
}

fn completions(shell: clap_complete::Shell) -> Result<(), Error> {
    let mut command = Cli::command();
    let name = command.get_name().to_owned();
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut command, name, &mut script);

    let stdout = io::stdout();
    let mut writer = stdout.lock();
    match writer.write_all(&script).and_then(|()| writer.flush()) {
        Ok(()) => Ok(()),
        // A closed pipe (for example `| head`) is not a failure worth reporting.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resource_identifiers_are_path_encoded() {
        assert_eq!(super::segment("model/one two"), "model%2Fone%20two");
    }
}
