use std::fmt;

use reqwest::header::{HeaderMap, RETRY_AFTER};
use reqwest::redirect::Policy;
use reqwest::{Method, StatusCode, Url};
use serde::Deserialize;
use serde_json::Value;

use crate::config::normalize_base_url;
use crate::error::{ApiError, Error};

const REQUEST_ID: &str = "x-request-id";
const IDEMPOTENCY_KEY: &str = "idempotency-key";
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
const MAX_RAW_ERROR_BYTES: usize = 512;

#[derive(Clone)]
pub struct ApiClient {
    http: reqwest::Client,
    base_url: Url,
    token: String,
}

impl fmt::Debug for ApiClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ApiClient")
            .field("base_url", &self.base_url)
            .field("token", &"[REDACTED]")
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RequestOptions<'a> {
    pub request_id: Option<&'a str>,
    pub idempotency_key: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Debug, Deserialize)]
struct ErrorBody {
    #[serde(rename = "type")]
    error_type: Option<String>,
    code: Option<String>,
    message: Option<String>,
    resource_id: Option<String>,
}

impl ApiClient {
    /// Build a client for the management API.
    ///
    /// # Errors
    ///
    /// Returns an error when the token is blank or invalid, the URL is invalid, or the HTTP
    /// client cannot be constructed.
    pub fn new(base_url: &str, token: String, timeout_seconds: u64) -> Result<Self, Error> {
        validate_token(&token)?;

        let base_url = normalize_base_url(base_url)?;
        let http = reqwest::Client::builder()
            .user_agent(concat!("tokenchange-cli/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(timeout_seconds))
            .redirect(Policy::none())
            .build()?;

        Ok(Self {
            http,
            base_url,
            token,
        })
    }

    /// Send one authenticated management API request.
    ///
    /// # Errors
    ///
    /// Returns transport and response-decoding errors. Non-success responses are returned as
    /// structured API errors.
    pub async fn request(
        &self,
        method: Method,
        path: &str,
        query: &[(String, String)],
        body: Option<Value>,
        options: RequestOptions<'_>,
    ) -> Result<Option<Value>, Error> {
        let url = self
            .base_url
            .join(path.trim_start_matches('/'))
            .map_err(|error| Error::Config(format!("invalid request path: {error}")))?;
        let is_post = method == Method::POST;
        let mut request = self
            .http
            .request(method, url)
            .bearer_auth(&self.token)
            .query(query);

        if let Some(request_id) = options.request_id {
            request = request.header(REQUEST_ID, request_id);
        }
        if let Some(idempotency_key) = options.idempotency_key.filter(|_| is_post) {
            request = request.header(IDEMPOTENCY_KEY, idempotency_key);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }

        let mut response = request.send().await?;
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = read_bounded_body(&mut response).await?;

        if status.is_success() {
            if bytes.is_empty() || status == StatusCode::NO_CONTENT {
                return Ok(None);
            }
            return serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(Error::from);
        }

        Err(Error::Api(Box::new(api_error(status, &headers, &bytes))))
    }
}

pub(crate) fn validate_token(token: &str) -> Result<(), Error> {
    if token.trim().is_empty() {
        return Err(Error::Config("the API token cannot be empty".into()));
    }
    if token.trim() != token || token.chars().any(char::is_control) {
        return Err(Error::Config(
            "the API token cannot contain surrounding whitespace or control characters".into(),
        ));
    }
    Ok(())
}

async fn read_bounded_body(response: &mut reqwest::Response) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(Error::Config(format!(
                "response body exceeded the {MAX_RESPONSE_BYTES}-byte limit"
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn api_error(status: StatusCode, headers: &HeaderMap, bytes: &[u8]) -> ApiError {
    let envelope = serde_json::from_slice::<ErrorEnvelope>(bytes).ok();
    let message = envelope
        .as_ref()
        .and_then(|envelope| envelope.error.message.clone())
        .unwrap_or_else(|| {
            if bytes.is_empty() {
                status
                    .canonical_reason()
                    .unwrap_or("request failed")
                    .to_owned()
            } else {
                truncate_raw_error(bytes)
            }
        });

    ApiError {
        status,
        error_type: envelope
            .as_ref()
            .and_then(|envelope| envelope.error.error_type.clone()),
        code: envelope
            .as_ref()
            .and_then(|envelope| envelope.error.code.clone()),
        message,
        resource_id: envelope
            .as_ref()
            .and_then(|envelope| envelope.error.resource_id.clone()),
        request_id: header(headers, REQUEST_ID),
        retry_after: header(headers, RETRY_AFTER.as_str()),
    }
}

fn truncate_raw_error(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    if text.len() <= MAX_RAW_ERROR_BYTES {
        return text.into_owned();
    }
    let mut end = MAX_RAW_ERROR_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}... (truncated)", &text[..end])
}

fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_malformed_tokens() {
        let error = ApiClient::new("https://api.tokenchange.io", " ".into(), 35)
            .expect_err("empty token should fail");
        assert!(error.to_string().contains("cannot be empty"));

        let newline = ApiClient::new("https://api.tokenchange.io", "tcg_test\n".into(), 35)
            .expect_err("token with newline should fail");
        assert!(newline.to_string().contains("control characters"));
    }

    #[test]
    fn debug_redacts_api_token() {
        let client = ApiClient::new("https://api.tokenchange.io", "tcg_secret_value".into(), 35)
            .expect("valid client");
        let rendered = format!("{client:?}");
        assert!(!rendered.contains("tcg_secret_value"));
        assert!(rendered.contains("[REDACTED]"));
    }

    #[test]
    fn rejects_unsupported_base_url_schemes() {
        let error =
            ApiClient::new("file:///tmp", "tcg_test".into(), 35).expect_err("file URL should fail");
        assert!(error.to_string().contains("http or https"));
    }

    #[test]
    fn truncates_large_raw_error_bodies() {
        let body = "x".repeat(MAX_RAW_ERROR_BYTES + 100);
        let truncated = truncate_raw_error(body.as_bytes());
        assert!(truncated.ends_with("... (truncated)"));
        assert!(truncated.len() < body.len());
    }
}
