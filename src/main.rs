use std::process::ExitCode;

use clap::Parser;
use tokenchange_cli::cli::Cli;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let compact = cli.compact;

    match tokenchange_cli::commands::run(cli).await {
        Ok(Some(value)) => match tokenchange_cli::output::print_json(&value, compact) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => report(&error),
        },
        Ok(None) => ExitCode::SUCCESS,
        Err(error) => report(&error),
    }
}

fn report(error: &tokenchange_cli::error::Error) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::FAILURE
}
