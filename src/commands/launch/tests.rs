use std::ffi::{OsStr, OsString};
use std::fs;

use serde_json::Value;

use super::agents::{self, LaunchPlan};
use super::catalog::{LaunchContext, Model};
use super::opencode;
use crate::cli::launch::{DEFAULT_CONTEXT_WINDOW, LaunchAgent, LaunchArgs};

fn args(agent: LaunchAgent) -> LaunchArgs {
    LaunchArgs {
        model: Some("provider/model".into()),
        inference_key: Some("ask_test".into()),
        inference_base_url: Some("https://inference.example/v1/".into()),
        context_window: DEFAULT_CONTEXT_WINDOW,
        agent,
        args: Vec::new(),
    }
}

fn discovery_args() -> LaunchArgs {
    let mut args = args(LaunchAgent::Claude);
    args.model = None;
    args
}

fn context(initial_model: &str) -> LaunchContext {
    LaunchContext {
        key: "ask_test".into(),
        anthropic_base_url: "https://inference.example".into(),
        openai_base_url: "https://inference.example/v1".into(),
        initial_model: initial_model.into(),
        context_window: DEFAULT_CONTEXT_WINDOW,
        models: vec![model(initial_model), model("provider/other")],
    }
}

fn model(id: &str) -> Model {
    Model {
        id: id.into(),
        owned_by: Some("Test provider".into()),
    }
}

fn env<'a>(plan: &'a LaunchPlan, name: &str) -> Option<&'a OsStr> {
    plan.env
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, value)| value.as_os_str())
}

fn env_text<'a>(plan: &'a LaunchPlan, name: &str) -> &'a str {
    env(plan, name)
        .and_then(OsStr::to_str)
        .unwrap_or_else(|| panic!("missing string environment variable {name}"))
}

fn assert_no_secret_in_arguments(plan: &LaunchPlan) {
    assert!(plan.args.iter().all(|argument| argument != "ask_test"));
}

#[test]
fn claude_exposes_the_live_catalog_in_its_session_model_picker() {
    let mut args = args(LaunchAgent::Claude);
    args.args = vec!["--print".into(), "two words".into()];
    let plan = agents::plan(&args, &context("provider/model")).expect("Claude plan");

    assert_eq!(plan.program, "claude");
    assert_eq!(plan.args[0], "--settings");
    assert_eq!(&plan.args[plan.args.len() - args.args.len()..], args.args);
    assert_eq!(
        env_text(&plan, "ANTHROPIC_BASE_URL"),
        "https://inference.example"
    );
    assert_eq!(env_text(&plan, "CLAUDE_CODE_MAX_CONTEXT_TOKENS"), "524288");
    assert_eq!(env_text(&plan, "ANTHROPIC_MODEL"), "provider/model");
    assert_eq!(
        env_text(&plan, "ANTHROPIC_SMALL_FAST_MODEL"),
        "provider/model"
    );
    assert_eq!(
        env_text(&plan, "CLAUDE_CODE_SUBAGENT_MODEL"),
        "provider/model"
    );
    assert_eq!(
        env_text(&plan, "ANTHROPIC_DEFAULT_OPUS_MODEL"),
        "provider/model"
    );
    assert_eq!(env_text(&plan, "ANTHROPIC_AUTH_TOKEN"), "ask_test");
    assert!(plan.env_remove.contains(&"ANTHROPIC_API_KEY"));
    assert!(plan.env_remove.contains(&"CLAUDE_CODE_USE_BEDROCK"));
    assert!(plan.env_remove.contains(&"CLAUDE_CODE_USE_VERTEX"));
    assert!(plan.env_remove.contains(&"CLAUDE_CODE_USE_FOUNDRY"));
    assert!(plan.env_remove.contains(&"TOKENCHANGE_API_TOKEN"));
    assert!(
        plan.env_remove
            .contains(&"TOKENCHANGE_PROVIDER_BEARER_TOKEN")
    );

    let settings: Value =
        serde_json::from_slice(&fs::read(&plan.args[1]).expect("read Claude settings"))
            .expect("Claude settings JSON");
    assert_eq!(settings["modelPicker"]["replaceBuiltInOptions"], true);
    assert_eq!(
        settings["modelPicker"]["options"][0]["model"],
        "provider/model"
    );
    assert_eq!(
        settings["modelPicker"]["options"][1]["model"],
        "provider/other"
    );
    assert_no_secret_in_arguments(&plan);
}

#[test]
fn codex_catalog_contains_all_models_and_is_removed_after_the_session() {
    let mut args = args(LaunchAgent::Codex);
    args.model = Some("model/with spaces".into());
    args.args = vec!["exec".into(), "--json".into(), "two words".into()];
    let plan = agents::plan(&args, &context("model/with spaces")).expect("Codex plan");
    let arguments: Vec<_> = plan
        .args
        .iter()
        .map(|argument| argument.to_string_lossy())
        .collect();
    let session_directory = plan
        .session_directory
        .as_ref()
        .expect("Codex session directory")
        .path()
        .to_owned();

    assert_eq!(plan.program, "codex");
    assert!(arguments.iter().any(|argument| {
        argument == "model_providers.tokenchange.base_url=\"https://inference.example/v1\""
    }));
    assert!(
        arguments
            .iter()
            .any(|argument| argument.starts_with("model_catalog_json="))
    );
    assert!(
        arguments
            .iter()
            .any(|argument| argument == "model_context_window=524288")
    );
    assert!(
        arguments
            .iter()
            .any(|argument| argument == "model=\"model/with spaces\"")
    );
    assert_eq!(&plan.args[plan.args.len() - args.args.len()..], args.args);
    assert_eq!(env_text(&plan, "TOKENCHANGE_API_KEY"), "ask_test");
    assert_no_secret_in_arguments(&plan);

    let catalog: Value = serde_json::from_slice(
        &fs::read(session_directory.join("models.json")).expect("read Codex catalog"),
    )
    .expect("Codex catalog JSON");
    assert_eq!(catalog["models"][0]["slug"], "model/with spaces");
    assert_eq!(catalog["models"][0]["context_window"], 524_288);
    assert_eq!(catalog["models"][0]["max_context_window"], 524_288);
    assert_eq!(catalog["models"][1]["slug"], "provider/other");
    assert_eq!(catalog["models"][1]["context_window"], 524_288);
    drop(plan);
    assert!(!session_directory.exists());
}

#[test]
fn opencode_uses_a_v2_overlay_without_literal_keys() {
    let plan = opencode::plan(
        &context("provider/model"),
        &["run".into(), "two words".into()],
    );
    let overlay: Value = serde_json::from_str(env_text(&plan, "OPENCODE_CONFIG_CONTENT"))
        .expect("OpenCode overlay JSON");
    assert_eq!(plan.args.first(), Some(&OsString::from("--standalone")));
    assert_eq!(overlay["model"], "tokenchange/provider/model");
    assert_eq!(
        overlay["providers"]["tokenchange"]["models"]["provider/model"]["name"],
        "provider/model"
    );
    assert_eq!(
        overlay["providers"]["tokenchange"]["models"]["provider/model"]["limit"]["context"],
        524_288
    );
    assert_eq!(
        overlay["providers"]["tokenchange"]["models"]["provider/other"]["name"],
        "provider/other"
    );
    assert_eq!(
        overlay["providers"]["tokenchange"]["models"]["provider/other"]["limit"]["context"],
        524_288
    );
    assert!(!overlay.to_string().contains("ask_test"));
    assert_no_secret_in_arguments(&plan);
}

#[test]
fn aider_uses_openai_chat_completions() {
    let plan =
        agents::plan(&args(LaunchAgent::Aider), &context("provider/model")).expect("Aider plan");
    assert_eq!(plan.program, "aider");
    assert_eq!(plan.args[..2], ["--model", "openai/provider/model"]);
    assert_eq!(plan.args[2], "--model-metadata-file");
    assert_eq!(env_text(&plan, "AIDER_OPENAI_API_KEY"), "ask_test");
    assert_eq!(
        env_text(&plan, "AIDER_OPENAI_API_BASE"),
        "https://inference.example/v1"
    );

    let metadata_path = plan.args[3]
        .clone()
        .into_string()
        .expect("UTF-8 metadata path");
    let session_directory = plan
        .session_directory
        .as_ref()
        .expect("Aider session directory")
        .path()
        .to_owned();
    let metadata: Value =
        serde_json::from_slice(&fs::read(&metadata_path).expect("read Aider metadata"))
            .expect("Aider metadata JSON");
    assert_eq!(
        metadata["openai/provider/model"]["max_input_tokens"],
        524_288
    );
    assert_eq!(
        metadata["openai/provider/other"]["max_input_tokens"],
        524_288
    );
    drop(plan);
    assert!(!session_directory.exists());
}

#[test]
fn overridden_context_window_reaches_every_harness() {
    let mut context = context("provider/model");
    context.context_window = 262_144;

    let claude = agents::plan(&args(LaunchAgent::Claude), &context).expect("Claude plan");
    assert_eq!(
        env_text(&claude, "CLAUDE_CODE_MAX_CONTEXT_TOKENS"),
        "262144"
    );

    let codex = agents::plan(&args(LaunchAgent::Codex), &context).expect("Codex plan");
    let codex_arguments: Vec<_> = codex
        .args
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    assert!(
        codex_arguments
            .iter()
            .any(|argument| argument == "model_context_window=262144")
    );
    let codex_directory = codex
        .session_directory
        .as_ref()
        .expect("Codex session directory")
        .path();
    let catalog: Value = serde_json::from_slice(
        &fs::read(codex_directory.join("models.json")).expect("read Codex catalog"),
    )
    .expect("Codex catalog JSON");
    assert_eq!(catalog["models"][0]["context_window"], 262_144);
    assert_eq!(catalog["models"][0]["max_context_window"], 262_144);

    let opencode = opencode::plan(&context, &[]);
    let overlay: Value = serde_json::from_str(env_text(&opencode, "OPENCODE_CONFIG_CONTENT"))
        .expect("OpenCode overlay JSON");
    assert_eq!(
        overlay["providers"]["tokenchange"]["models"]["provider/model"]["limit"]["context"],
        262_144
    );

    let aider = agents::plan(&args(LaunchAgent::Aider), &context).expect("Aider plan");
    let metadata_path = aider.args[3]
        .clone()
        .into_string()
        .expect("UTF-8 metadata path");
    let metadata: Value =
        serde_json::from_slice(&fs::read(&metadata_path).expect("read Aider metadata"))
            .expect("Aider metadata JSON");
    assert_eq!(
        metadata["openai/provider/model"]["max_input_tokens"],
        262_144
    );
}

#[test]
fn only_unauthorized_stored_keys_trigger_replacement() {
    fn api_error(status: reqwest::StatusCode) -> crate::error::Error {
        crate::error::Error::Api(Box::new(crate::error::ApiError {
            status,
            error_type: None,
            code: None,
            message: "test".into(),
            resource_id: None,
            request_id: None,
            retry_after: None,
        }))
    }

    assert!(super::is_unauthorized(&api_error(
        reqwest::StatusCode::UNAUTHORIZED
    )));
    assert!(!super::is_unauthorized(&api_error(
        reqwest::StatusCode::FORBIDDEN
    )));
    assert!(!super::is_unauthorized(&api_error(
        reqwest::StatusCode::INTERNAL_SERVER_ERROR
    )));
    assert!(!super::is_unauthorized(&crate::error::Error::Config(
        "test".into()
    )));
}

#[tokio::test]
async fn a_revoked_stored_key_is_replaced_saved_and_retried() {
    use std::cell::RefCell;

    use serde_json::json;
    use wiremock::matchers::{bearer_token, body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::client::RequestOptions;
    use crate::commands::launch::catalog::InferenceEndpoint;
    use crate::credentials::{InferenceKey, ResolvedCredentials};

    let inference = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(bearer_token("ask_revoked"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": {"type": "invalid_request_error", "code": "invalid_api_key", "message": "revoked"}
        })))
        .expect(1)
        .mount(&inference)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(bearer_token("ask_generated"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": "model/a"}]
        })))
        .expect(1)
        .mount(&inference)
        .await;

    let management = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "user_id": "user-1", "token_id": "token-1", "scopes": ["keys:write"]
        })))
        .expect(1)
        .mount(&management)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/keys"))
        .and(body_json(
            json!({"name": "tokenchange-launcher-key", "scope": "all"}),
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "key": {"id": "key-1"}, "secret": "ask_generated"
        })))
        .expect(1)
        .mount(&management)
        .await;

    let endpoint = InferenceEndpoint {
        root: inference.uri(),
        anthropic_base_url: inference.uri(),
        openai_base_url: format!("{}/v1", inference.uri()),
        overrides_known_context: false,
    };
    let saved = RefCell::new(None);
    let context = super::managed_context(
        &discovery_args(),
        &endpoint,
        Some(InferenceKey {
            id: "key-revoked".into(),
            secret: "ask_revoked".into(),
            user_id: Some("user-1".into()),
            inference_base_url: Some(inference.uri()),
        }),
        "test-context",
        35,
        RequestOptions::default(),
        super::ManagementHooks {
            resolve: || {
                Ok(ResolvedCredentials {
                    base_url: management.uri(),
                    token: "tcg_management".into(),
                })
            },
            save: |base_url: &str, key: &InferenceKey| {
                saved.replace(Some((
                    base_url.to_owned(),
                    key.id.clone(),
                    key.secret.clone(),
                )));
                Ok(())
            },
        },
    )
    .await
    .expect("replace revoked key");

    assert_eq!(context.key, "ask_generated");
    assert_eq!(context.initial_model, "model/a");
    assert_eq!(
        saved.into_inner(),
        Some((
            "test-context".into(),
            "key-1".into(),
            "ask_generated".into()
        ))
    );
}

#[tokio::test]
async fn a_valid_stored_key_skips_management_and_provisioning() {
    use serde_json::json;
    use wiremock::matchers::{bearer_token, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::client::RequestOptions;
    use crate::commands::launch::catalog::InferenceEndpoint;
    use crate::credentials::{InferenceKey, ResolvedCredentials};
    use crate::error::Error;

    let inference = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(bearer_token("ask_stored"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{"id": "model/a"}]
        })))
        .expect(1)
        .mount(&inference)
        .await;
    let endpoint = InferenceEndpoint {
        root: inference.uri(),
        anthropic_base_url: inference.uri(),
        openai_base_url: format!("{}/v1", inference.uri()),
        overrides_known_context: false,
    };

    let context = super::managed_context(
        &discovery_args(),
        &endpoint,
        Some(InferenceKey {
            id: "key-stored".into(),
            secret: "ask_stored".into(),
            user_id: Some("user-1".into()),
            inference_base_url: Some(inference.uri()),
        }),
        "test-context",
        35,
        RequestOptions::default(),
        super::ManagementHooks {
            resolve: || -> Result<ResolvedCredentials, Error> {
                panic!("management resolution should not happen")
            },
            save: |_: &str, _: &InferenceKey| panic!("another key should not be saved"),
        },
    )
    .await
    .expect("reuse valid stored key");
    assert_eq!(context.key, "ask_stored");
}

#[tokio::test]
async fn failed_keychain_save_revokes_newly_provisioned_key() {
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::client::RequestOptions;
    use crate::commands::launch::catalog::InferenceEndpoint;
    use crate::credentials::{InferenceKey, ResolvedCredentials};
    use crate::error::Error;

    let management = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "user_id": "user-1", "token_id": "token-1", "scopes": ["keys:write"]
        })))
        .expect(1)
        .mount(&management)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/keys"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "key": {"id": "key-orphan"}, "secret": "ask_orphan"
        })))
        .expect(1)
        .mount(&management)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/keys/key-orphan/revoke"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "key-orphan"})))
        .expect(1)
        .mount(&management)
        .await;

    let endpoint = InferenceEndpoint {
        root: "https://inference.tokenchange.io".into(),
        anthropic_base_url: "https://inference.tokenchange.io".into(),
        openai_base_url: "https://inference.tokenchange.io/v1".into(),
        overrides_known_context: false,
    };
    let error = super::managed_context(
        &discovery_args(),
        &endpoint,
        None,
        "https://api.tokenchange.io/",
        35,
        RequestOptions::default(),
        super::ManagementHooks {
            resolve: || {
                Ok(ResolvedCredentials {
                    base_url: management.uri(),
                    token: "tcg_management".into(),
                })
            },
            save: |_: &str, _: &InferenceKey| {
                Err(Error::Config("simulated keychain failure".into()))
            },
        },
    )
    .await
    .err()
    .expect("save failure should propagate");
    assert!(error.to_string().contains("simulated keychain failure"));
}

#[test]
fn explicit_key_rejects_empty_and_padded_management_tokens() {
    assert_eq!(super::explicit_key(None).expect("none"), None);
    assert_eq!(
        super::explicit_key(Some("ask_valid")).expect("valid"),
        Some("ask_valid")
    );
    assert!(super::explicit_key(Some("")).is_err());
    assert!(super::explicit_key(Some("   ")).is_err());
    assert!(super::explicit_key(Some(" tcg_secret ")).is_err());
    assert!(super::explicit_key(Some("ask_secret\n")).is_err());
}

#[test]
fn windows_program_resolution_finds_cmd_shims_on_path() {
    let dir = tempfile::tempdir().expect("temp dir");
    let shim = dir.path().join("claude.cmd");
    fs::write(&shim, "@echo off\r\n").expect("write shim");

    let resolved = agents::resolve_windows_program(
        OsStr::new("claude"),
        Some(dir.path().as_os_str()),
        Some(OsStr::new(".COM;.EXE;.BAT;.CMD")),
    );
    assert_eq!(resolved.as_deref(), Some(shim.as_path()));
}
