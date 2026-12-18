mod agents;
mod catalog;
mod opencode;
mod provisioning;

#[cfg(test)]
mod tests;

use std::io::{self, IsTerminal};
use std::process::{ExitCode, ExitStatus, Stdio};

use tokio::process::Command;

use crate::cli::launch::{LaunchAgent, LaunchArgs};
use crate::client::RequestOptions;
use crate::error::Error;

pub async fn run(
    args: &LaunchArgs,
    management_token: Option<String>,
    management_base_url: Option<&str>,
    timeout: u64,
    options: RequestOptions<'_>,
) -> Result<ExitCode, Error> {
    let management_base_url = crate::credentials::selected_base_url(management_base_url)?;
    let endpoint = catalog::inference_endpoint(args, &management_base_url)?;
    let context = context(
        args,
        &endpoint,
        management_token,
        &management_base_url,
        timeout,
        options,
    )
    .await?;
    let plan = agents::plan(args, &context)?;
    if io::stderr().is_terminal() {
        let switch_command = match args.agent {
            LaunchAgent::OpenCode => "/models",
            LaunchAgent::Aider => "/model openai/<model>",
            LaunchAgent::Claude | LaunchAgent::Codex => "/model",
        };
        eprintln!(
            "Launching {} with {} ({} models available; switch with {switch_command})",
            args.agent.as_str(),
            context.initial_model,
            context.models.len()
        );
    }

    let program_name = agents::display_program(&plan.program);
    let resolved_program = agents::resolve_program(&plan.program);
    let mut command = Command::new(&resolved_program);
    command
        .args(&plan.args)
        .envs(plan.env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    for name in &plan.env_remove {
        command.env_remove(name);
    }

    let status = supervise_child(&mut command, &program_name).await?;
    Ok(exit_code(status))
}

async fn supervise_child(command: &mut Command, program_name: &str) -> Result<ExitStatus, Error> {
    #[cfg(unix)]
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
        .map_err(|source| Error::Launch {
        program: program_name.to_owned(),
        source,
    })?;
    #[cfg(windows)]
    let mut interrupt = tokio::signal::windows::ctrl_c().map_err(|source| Error::Launch {
        program: program_name.to_owned(),
        source,
    })?;

    let mut child = command.spawn().map_err(|source| Error::Launch {
        program: program_name.to_owned(),
        source,
    })?;

    // Ignore Ctrl-C in the supervisor while the child owns the terminal so interactive agents
    // handle SIGINT / CTRL_C_EVENT directly and session temp directories are still cleaned up.
    loop {
        tokio::select! {
            status = child.wait() => {
                return status.map_err(|source| Error::Launch {
                    program: program_name.to_owned(),
                    source,
                });
            }
            _ = interrupt.recv() => {}
        }
    }
}

async fn context(
    args: &LaunchArgs,
    endpoint: &catalog::InferenceEndpoint,
    management_token: Option<String>,
    management_base_url: &str,
    timeout: u64,
    options: RequestOptions<'_>,
) -> Result<catalog::LaunchContext, Error> {
    if let Some(key) = explicit_key(args.inference_key.as_deref())? {
        return catalog::discover(
            endpoint,
            key,
            args.model.as_deref(),
            args.context_window,
            timeout,
            options,
        )
        .await;
    }

    if endpoint.overrides_known_context {
        return Err(Error::Config(format!(
            "cannot reuse or auto-provision the keychain inference key for {management_base_url} with a non-default --inference-base-url ({}); pass --inference-key or set TOKENCHANGE_API_KEY explicitly",
            endpoint.root
        )));
    }

    let stored_key = crate::credentials::load_inference_key(management_base_url)?;
    managed_context(
        args,
        endpoint,
        stored_key,
        management_base_url,
        timeout,
        options,
        ManagementHooks {
            resolve: || crate::credentials::resolve(management_token, Some(management_base_url)),
            save: crate::credentials::save_inference_key,
        },
    )
    .await
}

struct ManagementHooks<R, S> {
    resolve: R,
    save: S,
}

async fn managed_context<R, S>(
    args: &LaunchArgs,
    endpoint: &catalog::InferenceEndpoint,
    stored_key: Option<crate::credentials::InferenceKey>,
    management_base_url: &str,
    timeout: u64,
    options: RequestOptions<'_>,
    hooks: ManagementHooks<R, S>,
) -> Result<catalog::LaunchContext, Error>
where
    R: FnOnce() -> Result<crate::credentials::ResolvedCredentials, Error>,
    S: FnOnce(&str, &crate::credentials::InferenceKey) -> Result<(), Error>,
{
    let stored_key = stored_key.filter(|key| {
        key.inference_base_url
            .as_deref()
            .is_none_or(|stored_url| stored_url == endpoint.root)
    });

    if let Some(key) = stored_key {
        match catalog::discover(
            endpoint,
            &key.secret,
            args.model.as_deref(),
            args.context_window,
            timeout,
            options,
        )
        .await
        {
            Ok(context) => return Ok(context),
            Err(error) if is_unauthorized(&error) => {}
            Err(error) => return Err(error),
        }
    }

    let management = (hooks.resolve)()?;
    let key = provisioning::provision(&management, &endpoint.root, timeout, options).await?;
    if let Err(error) = (hooks.save)(management_base_url, &key) {
        provisioning::best_effort_revoke(&management, &key.id, timeout, options).await;
        return Err(error);
    }
    eprintln!(
        "Created inference key `{}` for {management_base_url}",
        provisioning::LAUNCHER_KEY_NAME
    );
    catalog::discover(
        endpoint,
        &key.secret,
        args.model.as_deref(),
        args.context_window,
        timeout,
        options,
    )
    .await
}

fn explicit_key(provided: Option<&str>) -> Result<Option<&str>, Error> {
    let Some(raw) = provided else {
        return Ok(None);
    };
    let key = raw.trim();
    if key.is_empty() {
        return Err(Error::Config(
            "the inference key cannot be empty; omit --inference-key or TOKENCHANGE_API_KEY to use a keychain key"
                .into(),
        ));
    }
    if key.starts_with("tcg_") {
        return Err(Error::Config(
            "the supplied credential is a management API token; use an ask_ inference key, or omit it to provision one automatically"
                .into(),
        ));
    }
    if raw != key || key.chars().any(char::is_control) {
        return Err(Error::Config(
            "the inference key cannot contain surrounding whitespace or control characters".into(),
        ));
    }
    Ok(Some(key))
}

fn is_unauthorized(error: &Error) -> bool {
    matches!(error, Error::Api(api) if api.status == reqwest::StatusCode::UNAUTHORIZED)
}

fn exit_code(status: ExitStatus) -> ExitCode {
    if status.success() {
        return ExitCode::SUCCESS;
    }
    #[cfg(unix)]
    let signal = {
        use std::os::unix::process::ExitStatusExt;
        status.signal()
    };
    #[cfg(not(unix))]
    let signal: Option<i32> = None;

    let code = status
        .code()
        .or_else(|| signal.map(|signal| 128 + signal))
        .unwrap_or(1);
    let code = u8::try_from(code).unwrap_or(1);
    ExitCode::from(code)
}
