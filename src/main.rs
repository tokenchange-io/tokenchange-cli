use std::process::ExitCode;

use clap::Parser;
use tokenchange_cli::cli::Cli;
use tokenchange_cli::commands::CommandOutcome;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let compact = cli.compact;
    let json = cli.json;

    match tokenchange_cli::commands::run(cli).await {
        Ok(CommandOutcome::Output(Some(output))) => match if json {
            tokenchange_cli::output::print_json(&output.value, compact)
        } else {
            tokenchange_cli::output::print_human_with_view(&output.value, output.view)
        } {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => report(&error),
        },
        Ok(CommandOutcome::Output(None)) => ExitCode::SUCCESS,
        Ok(CommandOutcome::Exit(code)) => code,
        Err(error) => report(&error),
    }
}

fn report(error: &tokenchange_cli::error::Error) -> ExitCode {
    eprintln!("error: {error}");
    error.exit_code()
}
