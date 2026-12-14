use reqwest::Method;
use serde_json::json;
use tokenchange_cli::client::{ApiClient, RequestOptions};
use tokenchange_cli::error::Error;
use wiremock::matchers::{bearer_token, body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn sends_authentication_query_and_headers() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/provider/endpoints/endpoint-1/pause"))
        .and(bearer_token("tcg_test"))
        .and(query_param("source", "test"))
        .and(header("x-request-id", "request-1"))
        .and(header("idempotency-key", "mutation-1"))
        .and(body_json(json!({})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "paused"})))
        .expect(1)
        .mount(&server)
        .await;

    let client = ApiClient::new(&server.uri(), "tcg_test".into(), 35).expect("valid client");
    let response = client
        .request(
            Method::POST,
            "/v1/provider/endpoints/endpoint-1/pause",
            &[("source".into(), "test".into())],
            Some(json!({})),
            RequestOptions {
                request_id: Some("request-1"),
                idempotency_key: Some("mutation-1"),
            },
        )
        .await
        .expect("request should succeed");

    assert_eq!(response, Some(json!({"status": "paused"})));
}

#[tokio::test]
async fn supports_an_api_mounted_below_a_base_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/proxy/v1/balance"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"balance_micro": 42})))
        .expect(1)
        .mount(&server)
        .await;

    let client = ApiClient::new(&format!("{}/proxy/", server.uri()), "tcg_test".into(), 35)
        .expect("valid client");
    let response = client
        .request(
            Method::GET,
            "/v1/balance",
            &[],
            None,
            RequestOptions::default(),
        )
        .await
        .expect("request should succeed");

    assert_eq!(response, Some(json!({"balance_micro": 42})));
}

#[tokio::test]
async fn decodes_api_errors_and_support_headers() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/balance"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("x-request-id", "request-42")
                .insert_header("retry-after", "17")
                .set_body_json(json!({
                    "error": {
                        "type": "rate_limit_error",
                        "code": "rate_limited",
                        "message": "Too many requests"
                    }
                })),
        )
        .mount(&server)
        .await;

    let client = ApiClient::new(&server.uri(), "tcg_test".into(), 35).expect("valid client");
    let error = client
        .request(
            Method::GET,
            "/v1/balance",
            &[],
            None,
            RequestOptions::default(),
        )
        .await
        .expect_err("rate limit should fail");

    let Error::Api(error) = error else {
        panic!("expected API error");
    };
    assert_eq!(error.status, 429);
    assert_eq!(error.code.as_deref(), Some("rate_limited"));
    assert_eq!(error.request_id.as_deref(), Some("request-42"));
    assert_eq!(error.retry_after.as_deref(), Some("17"));
    assert_eq!(
        error.to_string(),
        "API returned 429 Too Many Requests (rate_limited): Too many requests\n\
         request id: request-42\nretry after: 17 seconds"
    );
}

#[tokio::test]
async fn handles_no_content_responses() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    let client = ApiClient::new(&server.uri(), "tcg_test".into(), 35).expect("valid client");
    let response = client
        .request(
            Method::DELETE,
            "/v1/provider/endpoints/endpoint-1",
            &[],
            None,
            RequestOptions::default(),
        )
        .await
        .expect("request should succeed");

    assert_eq!(response, None);
}

#[tokio::test]
async fn does_not_follow_http_redirects() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/balance"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("location", "https://evil.example/steal-token"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let client = ApiClient::new(&server.uri(), "tcg_test".into(), 35).expect("valid client");
    let error = client
        .request(
            Method::GET,
            "/v1/balance",
            &[],
            None,
            RequestOptions::default(),
        )
        .await
        .expect_err("redirects should not be followed");

    let Error::Api(api_error) = error else {
        panic!("expected API error for 302 redirect");
    };
    assert_eq!(api_error.status, 302);
}
