use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
#[cfg(any(windows, test))]
use std::path::Path;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::catalog::{LaunchContext, Model};
use super::opencode;
use crate::cli::launch::{LaunchAgent, LaunchArgs};
use crate::error::Error;

pub struct LaunchPlan {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub env: Vec<(&'static str, OsString)>,
    pub env_remove: Vec<&'static str>,
    pub session_directory: Option<tempfile::TempDir>,
}

impl LaunchPlan {
    pub(super) fn new(program: impl Into<OsString>, key: &str) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            env: vec![("TOKENCHANGE_API_KEY", OsString::from(key))],
            // Never expose management or provider credentials/endpoints to agent hooks and tools.
            env_remove: vec![
                "TOKENCHANGE_API_TOKEN",
                "TOKENCHANGE_BASE_URL",
                "TOKENCHANGE_PROVIDER_BEARER_TOKEN",
            ],
            session_directory: None,
        }
    }

    pub(super) fn env(&mut self, name: &'static str, value: impl Into<OsString>) {
        self.env.push((name, value.into()));
    }
}

pub fn plan(args: &LaunchArgs, context: &LaunchContext) -> Result<LaunchPlan, Error> {
    match args.agent {
        LaunchAgent::Claude => claude(context, &args.args),
        LaunchAgent::Codex => codex(context, &args.args),
        LaunchAgent::OpenCode => Ok(opencode::plan(context, &args.args)),
        LaunchAgent::Aider => aider(context, &args.args),
    }
}

fn claude(context: &LaunchContext, forwarded: &[OsString]) -> Result<LaunchPlan, Error> {
    let mut plan = LaunchPlan::new("claude", &context.key);
    plan.env("ANTHROPIC_AUTH_TOKEN", &context.key);
    plan.env("ANTHROPIC_BASE_URL", &context.anthropic_base_url);
    plan.env(
        "CLAUDE_CODE_MAX_CONTEXT_TOKENS",
        context.context_window.to_string(),
    );
    for name in [
        "ANTHROPIC_MODEL",
        "ANTHROPIC_SMALL_FAST_MODEL",
        "CLAUDE_CODE_SUBAGENT_MODEL",
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        "ANTHROPIC_DEFAULT_FABLE_MODEL",
    ] {
        plan.env(name, &context.initial_model);
    }
    plan.env_remove.extend([
        "ANTHROPIC_API_KEY",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
        "CLAUDE_CODE_USE_FOUNDRY",
    ]);

    let options: Vec<_> = context
        .models
        .iter()
        .map(|model| {
            json!({
                "model": model.id,
                "label": model.id,
                "description": model_description(model)
            })
        })
        .collect();
    let settings = json!({
        "modelPicker": {
            "options": options,
            "replaceBuiltInOptions": true
        }
    });
    let settings_path = session_file(&mut plan, "claude", "settings.json", &settings)?;
    plan.args.push(OsString::from("--settings"));
    plan.args.push(settings_path.into_os_string());
    plan.args.extend_from_slice(forwarded);
    Ok(plan)
}

fn codex(context: &LaunchContext, forwarded: &[OsString]) -> Result<LaunchPlan, Error> {
    let mut plan = LaunchPlan::new("codex", &context.key);
    let models: Vec<_> = context
        .models
        .iter()
        .enumerate()
        .map(|(priority, model)| {
            json!({
                "slug": model.id,
                "display_name": model.id,
                "description": model_description(model),
                "base_instructions": "Help the user with their coding tasks.",
                "supported_reasoning_levels": [],
                "shell_type": "shell_command",
                "visibility": "list",
                "supported_in_api": true,
                "priority": priority,
                "context_window": context.context_window,
                "max_context_window": context.context_window,
                "support_verbosity": false,
                "truncation_policy": { "mode": "tokens", "limit": 10000 },
                "experimental_supported_tools": []
            })
        })
        .collect();
    let catalog_path = session_file(
        &mut plan,
        "codex",
        "models.json",
        &json!({ "models": models }),
    )?;
    let catalog_path_str = catalog_path.to_str().ok_or_else(|| {
        Error::Config("the temporary session directory path must be valid UTF-8 for Codex".into())
    })?;

    let overrides = [
        "model_provider=\"tokenchange\"".into(),
        "model_providers.tokenchange.name=\"TokenChange\"".into(),
        format!(
            "model_providers.tokenchange.base_url={}",
            toml_string(&context.openai_base_url)
        ),
        "model_providers.tokenchange.env_key=\"TOKENCHANGE_API_KEY\"".into(),
        "model_providers.tokenchange.wire_api=\"responses\"".into(),
        "model_providers.tokenchange.requires_openai_auth=false".into(),
        format!("model_catalog_json={}", toml_string(catalog_path_str)),
        format!("model_context_window={}", context.context_window),
        format!("model={}", toml_string(&context.initial_model)),
        format!("review_model={}", toml_string(&context.initial_model)),
    ];
    for value in overrides {
        plan.args.push(OsString::from("-c"));
        plan.args.push(OsString::from(value));
    }
    plan.args.extend_from_slice(forwarded);
    Ok(plan)
}

fn aider(context: &LaunchContext, forwarded: &[OsString]) -> Result<LaunchPlan, Error> {
    let mut plan = LaunchPlan::new("aider", &context.key);
    plan.env("AIDER_OPENAI_API_KEY", &context.key);
    plan.env("AIDER_OPENAI_API_BASE", &context.openai_base_url);
    let metadata = serde_json::Map::from_iter(context.models.iter().map(|model| {
        (
            format!("openai/{}", model.id),
            json!({ "max_input_tokens": context.context_window }),
        )
    }));
    let metadata_path = session_file(
        &mut plan,
        "aider",
        "model-metadata.json",
        &Value::Object(metadata),
    )?;
    plan.args.push(OsString::from("--model"));
    plan.args
        .push(OsString::from(format!("openai/{}", context.initial_model)));
    plan.args.push(OsString::from("--model-metadata-file"));
    plan.args.push(metadata_path.into_os_string());
    plan.args.extend_from_slice(forwarded);
    Ok(plan)
}

fn model_description(model: &Model) -> String {
    model.owned_by.as_deref().map_or_else(
        || "TokenChange".into(),
        |owner| format!("TokenChange · {owner}"),
    )
}

fn session_file(
    plan: &mut LaunchPlan,
    agent: &str,
    name: &str,
    document: &Value,
) -> Result<PathBuf, Error> {
    if plan.session_directory.is_none() {
        plan.session_directory = Some(tempfile::tempdir().map_err(|source| Error::Launch {
            program: agent.into(),
            source,
        })?);
    }
    let directory = plan
        .session_directory
        .as_ref()
        .expect("session directory was initialized");
    let path = directory.path().join(name);
    let contents = serde_json::to_vec_pretty(document)?;
    fs::write(&path, contents).map_err(|source| Error::Launch {
        program: agent.into(),
        source,
    })?;
    Ok(path)
}

fn toml_string(value: &str) -> String {
    // JSON and TOML basic strings share the escapes emitted by serde_json.
    serde_json::to_string(value).expect("serializing a string cannot fail")
}

pub fn display_program(program: &OsStr) -> String {
    program.to_string_lossy().into_owned()
}

/// Resolve the agent executable path.
///
/// On Windows, `Command::new("claude")` only searches `.exe`, missing npm-installed `.cmd`/`.bat`
/// shims. Searching `PATH` with `PATHEXT` resolves `.exe`, `.cmd`, and `.bat` shims so Rust's
/// `Command` can execute them directly with safe batch argument escaping.
pub fn resolve_program(program: &OsStr) -> OsString {
    #[cfg(windows)]
    {
        let path_var = env::var_os("PATH");
        let pathext_var = env::var_os("PATHEXT");
        if let Some(resolved) =
            resolve_windows_program(program, path_var.as_deref(), pathext_var.as_deref())
        {
            return resolved.into_os_string();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = env::var_os("PATH");
    }
    program.to_os_string()
}

#[cfg(any(windows, test))]
pub(super) fn resolve_windows_program(
    program: &OsStr,
    path_var: Option<&OsStr>,
    pathext_var: Option<&OsStr>,
) -> Option<PathBuf> {
    let program_path = Path::new(program);
    if program_path.components().count() > 1 || program_path.extension().is_some() {
        return program_path.is_file().then(|| program_path.to_path_buf());
    }

    let extensions: Vec<String> = pathext_var
        .and_then(OsStr::to_str)
        .map(|value| {
            value
                .split(';')
                .map(str::trim)
                .filter(|ext| !ext.is_empty())
                .map(|ext| {
                    if ext.starts_with('.') {
                        ext.to_ascii_lowercase()
                    } else {
                        format!(".{}", ext.to_ascii_lowercase())
                    }
                })
                .collect()
        })
        .filter(|list: &Vec<String>| !list.is_empty())
        .unwrap_or_else(|| vec![".com".into(), ".exe".into(), ".bat".into(), ".cmd".into()]);

    let path_var = path_var?;
    let name = program.to_string_lossy();
    for dir in env::split_paths(path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for ext in &extensions {
            let candidate = dir.join(format!("{name}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
