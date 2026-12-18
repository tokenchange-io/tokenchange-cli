use std::fs;
use std::process::Command as ProcessCommand;

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::json;
use wiremock::matchers::{bearer_token, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const AGENT_SOURCE: &str = r#"
use std::{env, fs, process};
fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    for (name, value) in env::vars() {
        if name.starts_with("ANTHROPIC_")
            || name.starts_with("CLAUDE_CODE_")
            || name.starts_with("TOKENCHANGE_")
        {
            println!("{name}={value}");
        }
    }
    for pair in args.windows(2) {
        if pair[0] == "--settings" {
            println!("SETTINGS={}", fs::read_to_string(&pair[1]).unwrap_or_default());
        }
    }
    println!("ARGS={}", args.iter().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>().join("|"));
    process::exit(env::var("TOKENCHANGE_LAUNCH_TEST_STATUS").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
}
"#;

struct ClaudeFixture {
    directory: tempfile::TempDir,
}

impl ClaudeFixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().expect("temporary agent directory");
        let source = directory.path().join("agent.rs");
        fs::write(&source, AGENT_SOURCE).expect("write agent source");
        let executable = directory.path().join(if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        });
        let output = ProcessCommand::new("rustc")
            .arg(&source)
            .arg("--edition=2021")
            .arg("-o")
            .arg(&executable)
            .output()
            .expect("compile Claude fixture");
        assert!(
            output.status.success(),
            "fixture compilation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Self { directory }
    }

    fn configure(&self, command: &mut Command) {
        command.env("PATH", self.directory.path());
    }
}

async fn model_server(key: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(bearer_token(key))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object": "list",
            "data": [
                {"id": "provider/model", "object": "model", "owned_by": "provider"},
                {"id": "provider/other", "object": "model", "owned_by": "provider"}
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    server
}

fn command(server: &MockServer) -> Command {
    let mut command = Command::cargo_bin("tokenchange").expect("binary should exist");
    command
        .env_remove("TOKENCHANGE_API_KEY")
        .env_remove("TOKENCHANGE_INFERENCE_BASE_URL")
        .env("TOKENCHANGE_INFERENCE_BASE_URL", server.uri())
        .env("TOKENCHANGE_API_TOKEN", "tcg_management")
        .env("TOKENCHANGE_BASE_URL", "https://api.example");
    command
}

#[tokio::test]
async fn launch_discovers_models_and_exposes_them_through_the_child_picker() {
    let server = model_server("ask_test").await;
    let fixture = ClaudeFixture::new();
    let mut command = command(&server);
    fixture.configure(&mut command);
    command
        .env("TOKENCHANGE_API_KEY", "ask_test")
        .env("TOKENCHANGE_PROVIDER_BEARER_TOKEN", "upstream-secret")
        .args([
            "launch",
            "--inference-base-url",
            &format!("{}/v1", server.uri()),
            "claude",
            "--",
            "--child-flag",
            "two words",
        ]);

    command
        .assert()
        .success()
        .stdout(predicate::str::contains("ANTHROPIC_AUTH_TOKEN=ask_test"))
        .stdout(predicate::str::contains(format!(
            "ANTHROPIC_BASE_URL={}",
            server.uri()
        )))
        .stdout(predicate::str::contains("ANTHROPIC_MODEL=provider/model"))
        .stdout(predicate::str::contains(
            "CLAUDE_CODE_MAX_CONTEXT_TOKENS=524288",
        ))
        .stdout(predicate::str::contains("provider/other"))
        .stdout(predicate::str::contains("--child-flag|two words"))
        .stdout(predicate::str::contains("TOKENCHANGE_API_TOKEN=").not())
        .stdout(predicate::str::contains("TOKENCHANGE_BASE_URL=").not())
        .stdout(predicate::str::contains("TOKENCHANGE_PROVIDER_BEARER_TOKEN=").not());
}

#[tokio::test]
async fn launch_applies_an_explicit_context_window() {
    let server = model_server("ask_test").await;
    let fixture = ClaudeFixture::new();
    let mut command = command(&server);
    fixture.configure(&mut command);
    command.env("TOKENCHANGE_API_KEY", "ask_test").args([
        "launch",
        "--context-window",
        "256K",
        "claude",
    ]);

    command.assert().success().stdout(predicate::str::contains(
        "CLAUDE_CODE_MAX_CONTEXT_TOKENS=262144",
    ));
}

#[tokio::test]
async fn launch_propagates_child_status_and_explicit_key_precedence() {
    let server = model_server("ask_explicit").await;
    let fixture = ClaudeFixture::new();
    let mut command = command(&server);
    fixture.configure(&mut command);
    command
        .env("TOKENCHANGE_API_KEY", "ask_environment")
        .env("TOKENCHANGE_LAUNCH_TEST_STATUS", "42")
        .args([
            "launch",
            "--model",
            "provider/other",
            "--inference-key",
            "ask_explicit",
            "claude",
        ]);

    command
        .assert()
        .code(42)
        .stdout(predicate::str::contains(
            "ANTHROPIC_AUTH_TOKEN=ask_explicit",
        ))
        .stdout(predicate::str::contains("ANTHROPIC_MODEL=provider/other"));
}

#[tokio::test]
async fn launch_rejects_management_tokens_and_json_output() {
    let server = MockServer::start().await;
    let mut management = command(&server);
    management
        .env("TOKENCHANGE_API_KEY", "tcg_management")
        .args(["launch", "claude"]);
    management
        .assert()
        .code(2)
        .stderr(predicate::str::contains("ask_ inference key"));

    let mut json = command(&server);
    json.env("TOKENCHANGE_API_KEY", "ask_test")
        .args(["--json", "launch", "claude"]);
    json.assert()
        .code(2)
        .stderr(predicate::str::contains("child process owns the output"));

    let mut blank = command(&server);
    blank
        .env("TOKENCHANGE_API_KEY", "   ")
        .args(["launch", "claude"]);
    blank
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be empty"));

    let mut cross_endpoint = command(&server);
    cross_endpoint
        .env("TOKENCHANGE_BASE_URL", "https://api.tokenchange.io")
        .args(["launch", "claude"]);
    cross_endpoint
        .assert()
        .code(2)
        .stderr(predicate::str::contains("non-default --inference-base-url"));

    let mut invalid_context = command(&server);
    invalid_context
        .env("TOKENCHANGE_API_KEY", "ask_test")
        .args(["launch", "--context-window", "0", "claude"]);
    invalid_context
        .assert()
        .code(2)
        .stderr(predicate::str::contains("positive token count"));
}

#[tokio::test]
async fn launch_rejects_a_starting_model_outside_the_live_catalog() {
    let server = model_server("ask_test").await;
    let mut command = command(&server);
    command.env("TOKENCHANGE_API_KEY", "ask_test").args([
        "launch",
        "--model",
        "provider/missing",
        "claude",
    ]);
    command
        .assert()
        .code(2)
        .stderr(predicate::str::contains("not available"));
}

#[tokio::test]
async fn launch_reports_executable_spawn_failures() {
    let server = model_server("ask_test").await;
    let empty_path = tempfile::tempdir().expect("empty PATH directory");
    let mut command = command(&server);
    command
        .env("PATH", empty_path.path())
        .env("TOKENCHANGE_API_KEY", "ask_test")
        .args(["launch", "claude"]);
    command
        .assert()
        .code(1)
        .stderr(predicate::str::contains("could not launch"));
}
