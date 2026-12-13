use std::io;

use reqwest::StatusCode;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid configuration: {0}")]
    Config(String),

    #[error("request failed: {0}")]
    Transport(#[from] reqwest::Error),

    #[error("login did not succeed; the saved login was not changed: {0}")]
    LoginFailed(Box<Error>),

    #[error("could not access the OS keychain: {0}")]
    Keychain(#[from] keyring::Error),

    #[error("update failed: {0}")]
    Update(#[from] self_update::Error),

    #[error("could not process JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("could not write output: {0}")]
    Output(#[from] io::Error),

    #[error("{0}")]
    Api(Box<ApiError>),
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
        }
        write!(formatter, ": {}", self.message)?;
        if let Some(resource_id) = &self.resource_id {
            write!(formatter, "\nresource id: {resource_id}")?;
        }
        if let Some(request_id) = &self.request_id {
            write!(formatter, "\nrequest id: {request_id}")?;
        }
        if let Some(retry_after) = &self.retry_after {
            write!(formatter, "\nretry after: {retry_after} seconds")?;
        }
        Ok(())
    }
}
