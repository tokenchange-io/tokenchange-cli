use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn expect_request(
    server: &MockServer,
    http_method: &'static str,
    request_path: &'static str,
    query: &[(&'static str, &'static str)],
    body: Option<Value>,
) {
    let mut mock = Mock::given(method(http_method)).and(path(request_path));
    for (name, value) in query {
        mock = mock.and(query_param(*name, *value));
    }
    if let Some(body) = body {
        mock = mock.and(body_json(body));
    }
    mock.respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": true})))
        .expect(1)
        .mount(server)
        .await;
}

fn invoke(server: &MockServer, args: &[&str]) {
    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .env("TOKENCHANGE_BASE_URL", server.uri())
        .env_remove("TOKENCHANGE_PROVIDER_BEARER_TOKEN")
        .args(["--json", "--compact"])
        .args(args)
        .assert()
        .success()
        .stdout("{\"ok\":true}\n");
}

#[test]
fn auth_status_shows_overrides_without_contacting_a_server() {
    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .env("TOKENCHANGE_BASE_URL", "https://testing.tokenchange.io")
        .args(["auth", "status"])
        .assert()
        .success()
        .stdout(predicates::str::contains("Base URL"));

    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .env("TOKENCHANGE_BASE_URL", "https://testing.tokenchange.io")
        .args(["--json", "--compact", "auth", "status"])
        .assert()
        .success()
        .stdout(
            "{\"authenticated\":true,\"base_url\":\"https://testing.tokenchange.io/\",\"base_url_override\":true,\"credential_override\":true,\"credential_source\":\"override\"}\n",
        );
}

#[tokio::test]
async fn resource_responses_default_to_human_fields() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/balance"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "balance_micro": 4_425_214_715_i64,
            "currency": "CREDITS"
        })))
        .expect(1)
        .mount(&server)
        .await;

    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .env("TOKENCHANGE_BASE_URL", server.uri())
        .args(["billing", "balance"])
        .assert()
        .success()
        .stdout(predicates::str::contains("Balance: 4,425.214715"));
}

#[tokio::test]
async fn failed_login_reports_identity_validation_failure() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/me"))
        .and(wiremock::matchers::bearer_token("tcg_invalid"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": {
                "type": "authentication_error",
                "code": "invalid_token",
                "message": "Missing or invalid API token"
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_invalid")
        .env("TOKENCHANGE_BASE_URL", server.uri())
        .args(["auth", "login"])
        .assert()
        .failure()
        .stdout("")
        .stderr(predicates::str::contains(
            "login did not succeed; the saved login was not changed",
        ));
}

#[tokio::test]
async fn model_commands_cover_the_catalog_routes() {
    let server = MockServer::start().await;

    expect_request(
        &server,
        "GET",
        "/v1/models",
        &[("capability", "uncensored")],
        None,
    )
    .await;
    invoke(&server, &["models", "list", "--capability", "uncensored"]);

    expect_request(&server, "GET", "/v1/models/model-1", &[], None).await;
    invoke(&server, &["models", "get", "model-1"]);

    expect_request(
        &server,
        "GET",
        "/v1/models/model-1/endpoints",
        &[
            ("limit", "50"),
            ("cursor", "20"),
            ("sort", "throughput"),
            ("order", "desc"),
            ("capability", "structured_output"),
            ("quantization", "fp8"),
            ("min_output_tokens_per_sec", "42.5"),
        ],
        None,
    )
    .await;
    invoke(
        &server,
        &[
            "models",
            "endpoints",
            "list",
            "model-1",
            "--limit",
            "50",
            "--cursor",
            "20",
            "--sort",
            "throughput",
            "--order",
            "desc",
            "--capability",
            "structured_output",
            "--quantization",
            "fp8",
            "--min-output-tokens-per-sec",
            "42.5",
        ],
    );

    expect_request(&server, "GET", "/v1/endpoints/endpoint-1", &[], None).await;
    invoke(&server, &["models", "endpoints", "get", "endpoint-1"]);
}

#[tokio::test]
async fn key_commands_cover_reads_and_mutations() {
    let server = MockServer::start().await;

    expect_request(
        &server,
        "GET",
        "/v1/keys",
        &[("limit", "10"), ("cursor", "cursor-1")],
        None,
    )
    .await;
    invoke(
        &server,
        &["keys", "list", "--limit", "10", "--cursor", "cursor-1"],
    );

    expect_request(&server, "GET", "/v1/keys/key-1", &[], None).await;
    invoke(&server, &["keys", "get", "key-1"]);

    let body = json!({
        "name": "deploy pipeline",
        "scope": "endpoints",
        "endpoint_ids": ["endpoint-1", "endpoint-2"],
        "expires_at": "2027-01-01T00:00:00Z"
    });
    let mut create = Mock::given(method("POST"))
        .and(path("/v1/keys"))
        .and(header("idempotency-key", "create-key-1"))
        .and(body_json(body));
    create = create.and(wiremock::matchers::bearer_token("tcg_test"));
    create
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"ok": true})))
        .expect(1)
        .mount(&server)
        .await;
    invoke(
        &server,
        &[
            "keys",
            "create",
            "--name",
            "deploy pipeline",
            "--scope",
            "endpoints",
            "--endpoint-id",
            "endpoint-1",
            "--endpoint-id",
            "endpoint-2",
            "--expires-at",
            "2027-01-01T00:00:00Z",
            "--idempotency-key",
            "create-key-1",
        ],
    );

    expect_request(&server, "POST", "/v1/keys/key-1/rotate", &[], None).await;
    invoke(&server, &["keys", "rotate", "key-1", "--yes"]);

    expect_request(&server, "POST", "/v1/keys/key-1/revoke", &[], None).await;
    invoke(&server, &["keys", "revoke", "key-1", "--yes"]);
}

#[tokio::test]
async fn usage_and_billing_commands_encode_filters() {
    let server = MockServer::start().await;

    expect_request(
        &server,
        "GET",
        "/v1/usage/summary",
        &[("range", "24h")],
        None,
    )
    .await;
    invoke(&server, &["usage", "summary", "--range", "24h"]);

    expect_request(
        &server,
        "GET",
        "/v1/usage/series",
        &[("range", "30d"), ("granularity", "day")],
        None,
    )
    .await;
    invoke(
        &server,
        &["usage", "series", "--range", "30d", "--granularity", "day"],
    );

    expect_request(&server, "GET", "/v1/balance", &[], None).await;
    invoke(&server, &["billing", "balance"]);

    expect_request(
        &server,
        "GET",
        "/v1/transactions",
        &[
            ("limit", "25"),
            ("cursor", "transaction-cursor"),
            ("kind", "spend"),
        ],
        None,
    )
    .await;
    invoke(
        &server,
        &[
            "billing",
            "transactions",
            "--limit",
            "25",
            "--cursor",
            "transaction-cursor",
            "--kind",
            "spend",
        ],
    );
}

#[tokio::test]
async fn provider_account_and_endpoint_reads_are_covered() {
    let server = MockServer::start().await;

    expect_request(&server, "GET", "/v1/provider", &[], None).await;
    invoke(&server, &["provider", "account"]);

    expect_request(
        &server,
        "GET",
        "/v1/provider/earnings",
        &[("days", "90")],
        None,
    )
    .await;
    invoke(&server, &["provider", "earnings", "--days", "90"]);

    expect_request(
        &server,
        "GET",
        "/v1/provider/endpoints",
        &[("limit", "30"), ("cursor", "10"), ("model_id", "model-1")],
        None,
    )
    .await;
    invoke(
        &server,
        &[
            "provider",
            "endpoints",
            "list",
            "--limit",
            "30",
            "--cursor",
            "10",
            "--model-id",
            "model-1",
        ],
    );

    expect_request(
        &server,
        "GET",
        "/v1/provider/endpoints/endpoint-1",
        &[],
        None,
    )
    .await;
    invoke(&server, &["provider", "endpoints", "get", "endpoint-1"]);

    expect_request(
        &server,
        "GET",
        "/v1/provider/endpoints/endpoint-1/validations",
        &[
            ("limit", "15"),
            ("cursor", "2026-12-13T00:00:00Z"),
            ("suite", "tool_eval"),
        ],
        None,
    )
    .await;
    invoke(
        &server,
        &[
            "provider",
            "endpoints",
            "validations",
            "endpoint-1",
            "--limit",
            "15",
            "--cursor",
            "2026-12-13T00:00:00Z",
            "--suite",
            "tool_eval",
        ],
    );
}

#[tokio::test]
async fn provider_create_and_update_send_full_json_bodies() {
    let server = MockServer::start().await;

    expect_request(
        &server,
        "POST",
        "/v1/provider/endpoints",
        &[],
        Some(json!({
            "model_id": "model-1",
            "url": "https://provider.example.com/v1",
            "bearer_token": "upstream-secret",
            "upstream_model_name": "upstream-model",
            "pricing": {
                "input_per_million": ".5",
                "output_per_million": "2.25",
                "cached_per_million": "0.1"
            },
            "slots": 8,
            "context_window": 8192,
            "quantization": "fp8",
            "capabilities": ["tools", "structured_output"]
        })),
    )
    .await;
    invoke(
        &server,
        &[
            "provider",
            "endpoints",
            "create",
            "--model-id",
            "model-1",
            "--url",
            "https://provider.example.com/v1",
            "--bearer-token",
            "upstream-secret",
            "--input-per-million",
            ".5",
            "--output-per-million",
            "2.25",
            "--cached-per-million",
            "0.1",
            "--slots",
            "8",
            "--upstream-model-name",
            "upstream-model",
            "--context-window",
            "8192",
            "--quantization",
            "fp8",
            "--capability",
            "tools,structured_output",
        ],
    );

    expect_request(
        &server,
        "PUT",
        "/v1/provider/endpoints/endpoint-1",
        &[],
        Some(json!({
            "url": "https://provider.example.com/v2",
            "pricing": {
                "input_per_million": "1",
                "output_per_million": "3",
                "cached_per_million": "0.2"
            },
            "slots": 16,
            "capabilities": []
        })),
    )
    .await;
    // Even if TOKENCHANGE_PROVIDER_BEARER_TOKEN is exported in the shell, update preserves
    // the existing bearer token unless --bearer-token or --bearer-token-from-env is explicit.
    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .env("TOKENCHANGE_BASE_URL", server.uri())
        .env("TOKENCHANGE_PROVIDER_BEARER_TOKEN", "ambient-other-secret")
        .args([
            "--json",
            "--compact",
            "provider",
            "endpoints",
            "update",
            "endpoint-1",
            "--url",
            "https://provider.example.com/v2",
            "--input-per-million",
            "1",
            "--output-per-million",
            "3",
            "--cached-per-million",
            "0.2",
            "--slots",
            "16",
        ])
        .assert()
        .success()
        .stdout("{\"ok\":true}\n");
}

#[tokio::test]
async fn provider_update_reads_bearer_token_from_env_only_when_requested() {
    let server = MockServer::start().await;
    expect_request(
        &server,
        "PUT",
        "/v1/provider/endpoints/endpoint-1",
        &[],
        Some(json!({
            "url": "https://provider.example.com/v2",
            "bearer_token": "explicit-env-secret",
            "pricing": {
                "input_per_million": "1",
                "output_per_million": "3",
                "cached_per_million": "0.2"
            },
            "slots": 16,
            "capabilities": []
        })),
    )
    .await;
    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .env("TOKENCHANGE_BASE_URL", server.uri())
        .env("TOKENCHANGE_PROVIDER_BEARER_TOKEN", "explicit-env-secret")
        .args([
            "--json",
            "--compact",
            "provider",
            "endpoints",
            "update",
            "endpoint-1",
            "--url",
            "https://provider.example.com/v2",
            "--bearer-token-from-env",
            "--input-per-million",
            "1",
            "--output-per-million",
            "3",
            "--cached-per-million",
            "0.2",
            "--slots",
            "16",
        ])
        .assert()
        .success()
        .stdout("{\"ok\":true}\n");
}

#[tokio::test]
async fn provider_lifecycle_commands_cover_all_routes() {
    let server = MockServer::start().await;

    expect_request(
        &server,
        "POST",
        "/v1/provider/endpoints/endpoint-1/pause",
        &[],
        None,
    )
    .await;
    invoke(&server, &["provider", "endpoints", "pause", "endpoint-1"]);

    expect_request(
        &server,
        "POST",
        "/v1/provider/endpoints/endpoint-1/resume",
        &[],
        None,
    )
    .await;
    invoke(&server, &["provider", "endpoints", "resume", "endpoint-1"]);

    expect_request(
        &server,
        "POST",
        "/v1/provider/endpoints/endpoint-1/price-change/withdraw",
        &[],
        None,
    )
    .await;
    invoke(
        &server,
        &[
            "provider",
            "endpoints",
            "withdraw-price-change",
            "endpoint-1",
        ],
    );

    Mock::given(method("DELETE"))
        .and(path("/v1/provider/endpoints/endpoint-1"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .env("TOKENCHANGE_BASE_URL", server.uri())
        .args(["provider", "endpoints", "delete", "endpoint-1", "--yes"])
        .assert()
        .success()
        .stdout("");
}

#[test]
fn destructive_commands_require_confirmation_without_a_tty() {
    for args in [
        vec!["keys", "rotate", "key-1"],
        vec!["keys", "revoke", "key-1"],
        vec!["provider", "endpoints", "delete", "endpoint-1"],
    ] {
        assert_cmd::Command::cargo_bin("tokenchange")
            .expect("binary should exist")
            .env("TOKENCHANGE_API_TOKEN", "tcg_test")
            .env("TOKENCHANGE_BASE_URL", "https://api.tokenchange.io")
            .args(args)
            .assert()
            .failure()
            .code(3)
            .stderr(predicates::str::contains("operation cancelled"));
    }
}

#[test]
fn completions_generate_a_script_for_the_shell() {
    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(predicates::str::contains("tokenchange"));

    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .args(["--json", "completions", "bash"])
        .assert()
        .code(2)
        .stderr(predicates::str::contains("shell script"));
}

#[tokio::test]
async fn missing_resources_exit_with_a_distinct_code() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models/missing"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": {"type": "not_found", "message": "No such model"}
        })))
        .expect(1)
        .mount(&server)
        .await;

    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .env("TOKENCHANGE_BASE_URL", server.uri())
        .args(["models", "get", "missing"])
        .assert()
        .failure()
        .code(5);
}

#[test]
fn invalid_credentials_and_mutation_combinations_fail_cleanly() {
    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env_remove("TOKENCHANGE_API_TOKEN")
        .args([
            "--api-token",
            "",
            "--base-url",
            "https://api.tokenchange.io",
            "billing",
            "balance",
        ])
        .assert()
        .failure()
        .stderr(predicates::str::contains("the API token cannot be empty"));

    assert_cmd::Command::cargo_bin("tokenchange")
        .expect("binary should exist")
        .env("TOKENCHANGE_API_TOKEN", "tcg_test")
        .args([
            "--base-url",
            "http://api.tokenchange.io",
            "billing",
            "balance",
        ])
        .assert()
        .code(2)
        .stderr(predicates::str::contains("loopback"));

    for bad_id_args in [
        vec!["models", "get", ".."],
        vec!["keys", "revoke", ".", "--yes"],
        vec!["provider", "endpoints", "delete", "", "--yes"],
    ] {
        assert_cmd::Command::cargo_bin("tokenchange")
            .expect("binary should exist")
            .env("TOKENCHANGE_API_TOKEN", "tcg_test")
            .env("TOKENCHANGE_BASE_URL", "https://api.tokenchange.io")
            .args(bad_id_args)
            .assert()
            .code(2);
    }

    for args in [
        vec![
            "keys",
            "create",
            "--name",
            "test",
            "--scope",
            "all",
            "--endpoint-id",
            "endpoint-1",
        ],
        vec!["keys", "create", "--name", "test", "--scope", "endpoints"],
    ] {
        assert_cmd::Command::cargo_bin("tokenchange")
            .expect("binary should exist")
            .env("TOKENCHANGE_API_TOKEN", "tcg_test")
            .env("TOKENCHANGE_BASE_URL", "https://api.tokenchange.io")
            .args(args)
            .assert()
            .failure()
            .stderr(predicates::str::contains("error: invalid configuration"));
    }
}
