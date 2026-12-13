use reqwest::header::{HeaderMap, RETRY_AFTER};
use reqwest::{Method, StatusCode, Url};
use serde::Deserialize;
use serde_json::Value;

use crate::error::{ApiError, Error};

const REQUEST_ID: &str = "x-request-id";
const IDEMPOTENCY_KEY: &str = "idempotency-key";

#[derive(Clone)]
pub struct ApiClient {
    http: reqwest::Client,
    base_url: Url,
    token: String,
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
    /// Returns an error when the token is blank, the URL is invalid, or the HTTP client cannot
    /// be constructed.
    pub fn new(base_url: &str, token: String, timeout_seconds: u64) -> Result<Self, Error> {
        if token.trim().is_empty() {
            return Err(Error::Config("the API token cannot be empty".into()));
        }

        let mut base_url = Url::parse(base_url)
            .map_err(|error| Error::Config(format!("invalid base URL: {error}")))?;
        if !matches!(base_url.scheme(), "http" | "https") {
            return Err(Error::Config("the base URL must use http or https".into()));
        }
        if base_url.query().is_some() || base_url.fragment().is_some() {
            return Err(Error::Config(
                "the base URL cannot contain a query or fragment".into(),
            ));
        }
        let base_path = format!("{}/", base_url.path().trim_end_matches('/'));
        base_url.set_path(&base_path);
        base_url
            .set_username("")
            .map_err(|()| Error::Config("the base URL cannot contain user information".into()))?;
        base_url
            .set_password(None)
            .map_err(|()| Error::Config("the base URL cannot contain user information".into()))?;

        let http = reqwest::Client::builder()
            .user_agent(concat!("tokenchange-cli/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(timeout_seconds))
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

        let response = request.send().await?;
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.bytes().await?;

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
                String::from_utf8_lossy(bytes).into_owned()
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
    fn rejects_empty_tokens() {
        let error = ApiClient::new("https://api.tokenchange.io", " ".into(), 35)
            .err()
            .expect("empty token should fail");
        assert!(error.to_string().contains("cannot be empty"));
    }

    #[test]
    fn rejects_unsupported_base_url_schemes() {
        let error = ApiClient::new("file:///tmp", "tcg_test".into(), 35)
            .err()
            .expect("file URL should fail");
        assert!(error.to_string().contains("http or https"));
    }
}
