use std::process::ExitCode;

use clap::Parser;
use tokenchange_cli::cli::Cli;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let compact = cli.compact;
    let json = cli.json;

    match tokenchange_cli::commands::run(cli).await {
        Ok(Some(value)) => match if json {
            tokenchange_cli::output::print_json(&value, compact)
        } else {
            tokenchange_cli::output::print_human(&value)
        } {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => report(&error),
        },
        Ok(None) => ExitCode::SUCCESS,
        Err(error) => report(&error),
    }
}

fn report(error: &tokenchange_cli::error::Error) -> ExitCode {
    eprintln!("error: {error}");
    error.exit_code()
}
