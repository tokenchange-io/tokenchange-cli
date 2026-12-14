mod auth;
mod billing;
pub mod confirm;
mod keys;
mod launch;
mod models;
mod provider;
mod usage;

use std::io::{self, Write};
use std::process::ExitCode;

use clap::CommandFactory;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;

use crate::cli::auth::AuthCommand;
use crate::cli::billing::BillingCommand;
use crate::cli::keys::KeysCommand;
use crate::cli::models::{ModelEndpointsCommand, ModelsCommand};
use crate::cli::provider::{ProviderCommand, ProviderEndpointsCommand};
use crate::cli::usage::UsageCommand;
use crate::cli::{Cli, Command};
use crate::client::ApiClient;
use crate::error::Error;
use crate::output::OutputView;
use crate::{credentials, update};

const PATH_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

fn segment(value: &str) -> String {
    match value {
        "." => "%2E".into(),
        ".." => "%2E%2E".into(),
        _ => utf8_percent_encode(value, PATH_SEGMENT).to_string(),
    }
}

pub struct RenderedOutput {
    pub value: Value,
    pub view: OutputView,
}

pub enum CommandOutcome {
    Output(Option<RenderedOutput>),
    Exit(ExitCode),
}

fn rendered(value: Option<Value>, view: OutputView) -> CommandOutcome {
    CommandOutcome::Output(value.map(|value| RenderedOutput { value, view }))
}

/// Execute a parsed command.
///
/// # Errors
///
/// Returns configuration, keychain, launch, update, transport, JSON, or server errors.
pub async fn run(cli: Cli) -> Result<CommandOutcome, Error> {
    let options = cli.request_options();
    match &cli.command {
        Command::Auth { command } => {
            let view = match command {
                AuthCommand::Contexts => OutputView::Contexts,
                _ => OutputView::Auto,
            };
            return auth::run(
                command,
                cli.base_url.as_deref(),
                cli.api_token.as_deref(),
                cli.timeout,
                options,
            )
            .await
            .map(|value| rendered(Some(value), view));
        }
        Command::Update { check } => {
            let check = *check;
            let timeout = cli.timeout;
            let value = tokio::task::spawn_blocking(move || update::run(check, timeout))
                .await
                .map_err(|error| Error::Config(format!("update task failed: {error}")))??;
            return Ok(rendered(Some(value), OutputView::Auto));
        }
        Command::Completions { shell } => {
            if cli.json {
                return Err(Error::Config(
                    "--json cannot be used with completions because it outputs a shell script"
                        .into(),
                ));
            }
            return completions(*shell).map(|()| CommandOutcome::Output(None));
        }
        Command::Launch(command) => {
            if cli.json {
                return Err(Error::Config(
                    "--json cannot be used with launch because the child process owns the output"
                        .into(),
                ));
            }
            return launch::run(
                command,
                cli.api_token.clone(),
                cli.base_url.as_deref(),
                cli.timeout,
                options,
            )
            .await
            .map(CommandOutcome::Exit);
        }
        _ => {}
    }

    let resolved = credentials::resolve(cli.api_token.clone(), cli.base_url.as_deref())?;
    let client = ApiClient::new(&resolved.base_url, resolved.token, cli.timeout)?;
    let view = command_view(&cli.command);

    match &cli.command {
        Command::Models { command } => models::run(&client, options, command)
            .await
            .map(|value| rendered(value, view)),
        Command::Keys { command } => keys::run(&client, options, command)
            .await
            .map(|value| rendered(value, view)),
        Command::Usage { command } => usage::run(&client, options, command)
            .await
            .map(|value| rendered(value, view)),
        Command::Billing { command } => billing::run(&client, options, command)
            .await
            .map(|value| rendered(value, view)),
        Command::Provider { command } => provider::run(&client, options, command)
            .await
            .map(|value| rendered(value, view)),
        Command::Auth { .. }
        | Command::Update { .. }
        | Command::Completions { .. }
        | Command::Launch(_) => {
            unreachable!("local commands returned before API client creation")
        }
    }
}

fn command_view(command: &Command) -> OutputView {
    match command {
        Command::Models { command } => match command {
            ModelsCommand::List(_) => OutputView::Models,
            ModelsCommand::Get(_) => OutputView::Auto,
            ModelsCommand::Endpoints { command } => match command {
                ModelEndpointsCommand::List(_) => OutputView::Endpoints,
                ModelEndpointsCommand::Get(_) => OutputView::EndpointDetail,
            },
        },
        Command::Keys {
            command: KeysCommand::List(_),
        } => OutputView::Keys,
        Command::Usage {
            command: UsageCommand::Series(_),
        } => OutputView::UsageSeries,
        Command::Billing {
            command: BillingCommand::Transactions(_),
        } => OutputView::Transactions,
        Command::Provider { command } => match command {
            ProviderCommand::Account => OutputView::Auto,
            ProviderCommand::Earnings(_) => OutputView::Earnings,
            ProviderCommand::Endpoints { command } => match command.as_ref() {
                ProviderEndpointsCommand::List(_) => OutputView::ProviderEndpoints,
                ProviderEndpointsCommand::Get(_) => OutputView::EndpointDetail,
                ProviderEndpointsCommand::Validations(_) => OutputView::Validations,
                _ => OutputView::Auto,
            },
        },
        _ => OutputView::Auto,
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
        assert_eq!(super::segment("."), "%2E");
        assert_eq!(super::segment(".."), "%2E%2E");
    }
}
