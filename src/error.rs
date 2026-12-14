use std::io;
use std::process::ExitCode;

use reqwest::StatusCode;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid configuration: {0}")]
    Config(String),

    #[error("request failed: {0}")]
    Transport(#[from] reqwest::Error),

    #[error("login did not succeed; the saved login was not changed: {0}")]
    LoginFailed(Box<Error>),

    #[error(
        "logout could not revoke the launcher inference key; local credentials were not changed: {0}"
    )]
    LogoutFailed(Box<Error>),

    #[error("operation cancelled")]
    Cancelled,

    #[error("could not access the OS keychain: {0}")]
    Keychain(#[from] keyring::Error),

    #[error("update failed: {0}")]
    Update(#[from] self_update::Error),

    #[error("could not process JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("could not write output: {0}")]
    Output(#[from] io::Error),

    #[error("could not launch `{program}`: {source}")]
    Launch {
        program: String,
        #[source]
        source: io::Error,
    },

    #[error("{0}")]
    Api(Box<ApiError>),
}

impl Error {
    /// Map an error to a stable process exit code for scripting.
    ///
    /// The codes are a committed part of the CLI contract:
    ///
    /// - `1` — a general failure that does not fit a more specific category.
    /// - `2` — invalid usage or configuration, including a missing or empty token.
    /// - `3` — a cancelled interactive confirmation.
    /// - `4` — authentication or authorization was rejected by the server (401, 403).
    /// - `5` — the requested resource was not found (404).
    /// - `6` — the request was rate limited (429).
    /// - `7` — a network or transport failure before a response was received.
    /// - `8` — the server reported an error (5xx).
    pub fn exit_code(&self) -> ExitCode {
        let code = match self {
            Self::Config(_) => 2,
            Self::Cancelled => 3,
            Self::LoginFailed(inner) | Self::LogoutFailed(inner) => return inner.exit_code(),
            Self::Transport(_) => 7,
            Self::Api(error) => match error.status.as_u16() {
                401 | 403 => 4,
                404 => 5,
                429 => 6,
                500..=599 => 8,
                _ => 1,
            },
            Self::Keychain(_)
            | Self::Update(_)
            | Self::Json(_)
            | Self::Output(_)
            | Self::Launch { .. } => 1,
        };
        ExitCode::from(code)
    }
}

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub error_type: Option<String>,
    pub code: Option<String>,
    pub message: String,
    pub resource_id: Option<String>,
    pub request_id: Option<String>,
    pub retry_after: Option<String>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "API returned {}", self.status)?;
        if let Some(code) = &self.code {
            write!(formatter, " ({code})")?;
        } else if let Some(error_type) = &self.error_type {
            write!(formatter, " ({error_type})")?;
        }
        write!(formatter, ": {}", self.message)?;
        if let Some(resource_id) = &self.resource_id {
            write!(formatter, "\nresource id: {resource_id}")?;
        }
        if let Some(request_id) = &self.request_id {
            write!(formatter, "\nrequest id: {request_id}")?;
        }
        if let Some(retry_after) = &self.retry_after {
            let trimmed = retry_after.trim();
            if !trimmed.is_empty() && trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
                write!(formatter, "\nretry after: {trimmed} seconds")?;
            } else {
                write!(formatter, "\nretry after: {trimmed}")?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(status: u16) -> Error {
        Error::Api(Box::new(ApiError {
            status: StatusCode::from_u16(status).expect("valid status"),
            error_type: None,
            code: None,
            message: "failure".into(),
            resource_id: None,
            request_id: None,
            retry_after: None,
        }))
    }

    #[test]
    fn exit_codes_distinguish_failure_categories() {
        assert_eq!(
            format!("{:?}", Error::Config("x".into()).exit_code()),
            format!("{:?}", ExitCode::from(2))
        );
        assert_eq!(
            format!("{:?}", Error::Cancelled.exit_code()),
            format!("{:?}", ExitCode::from(3))
        );
        assert_eq!(
            format!("{:?}", api(401).exit_code()),
            format!("{:?}", ExitCode::from(4))
        );
        assert_eq!(
            format!("{:?}", api(404).exit_code()),
            format!("{:?}", ExitCode::from(5))
        );
        assert_eq!(
            format!("{:?}", api(429).exit_code()),
            format!("{:?}", ExitCode::from(6))
        );
        assert_eq!(
            format!("{:?}", api(503).exit_code()),
            format!("{:?}", ExitCode::from(8))
        );
    }

    #[test]
    fn login_and_logout_failures_use_the_underlying_category() {
        for error in [
            Error::LoginFailed(Box::new(api(401))),
            Error::LogoutFailed(Box::new(api(401))),
        ] {
            assert_eq!(
                format!("{:?}", error.exit_code()),
                format!("{:?}", ExitCode::from(4))
            );
        }
    }

    #[test]
    fn retry_after_handles_both_seconds_and_http_dates() {
        let seconds = ApiError {
            status: StatusCode::TOO_MANY_REQUESTS,
            error_type: Some("rate_limit_error".into()),
            code: None,
            message: "slow down".into(),
            resource_id: None,
            request_id: None,
            retry_after: Some("17".into()),
        };
        assert!(seconds.to_string().contains("(rate_limit_error)"));
        assert!(seconds.to_string().contains("retry after: 17 seconds"));

        let date = ApiError {
            status: StatusCode::TOO_MANY_REQUESTS,
            error_type: None,
            code: None,
            message: "slow down".into(),
            resource_id: None,
            request_id: None,
            retry_after: Some("Wed, 21 Oct 2026 07:28:00 GMT".into()),
        };
        let rendered = date.to_string();
        assert!(rendered.contains("retry after: Wed, 21 Oct 2026 07:28:00 GMT"));
        assert!(!rendered.contains("GMT seconds"));
    }
}
