use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cli::AuthCommand;
use crate::client::{ApiClient, RequestOptions};
use crate::credentials;
use crate::error::Error;

#[derive(Debug, Deserialize, Serialize)]
struct Identity {
    user_id: String,
    token_id: String,
    scopes: Vec<String>,
}

pub async fn run(
    command: &AuthCommand,
    base_url: Option<&str>,
    provided_token: Option<&str>,
    timeout: u64,
    options: RequestOptions<'_>,
) -> Result<Value, Error> {
    match command {
        AuthCommand::Login => login(base_url, provided_token, timeout, options).await,
        AuthCommand::Status => status(base_url, provided_token),
        AuthCommand::Contexts => contexts(),
        AuthCommand::Switch { base_url } => switch(base_url),
        AuthCommand::Logout => logout(base_url, provided_token.is_some()),
    }
}

async fn login(
    base_url: Option<&str>,
    provided_token: Option<&str>,
    timeout: u64,
    options: RequestOptions<'_>,
) -> Result<Value, Error> {
    let base_url = credentials::selected_base_url(base_url)?;
    let token = match provided_token {
        Some(token) => token.to_owned(),
        None => rpassword::prompt_password("TokenChange API token: ")
            .map_err(|error| Error::Config(format!("could not read the API token: {error}")))?,
    };

    let client = ApiClient::new(&base_url, token.clone(), timeout).map_err(login_failed)?;
    let identity = client
        .request(Method::GET, "/v1/me", &[], None, options)
        .await
        .map_err(login_failed)?;
    let identity = parse_identity(identity).map_err(login_failed)?;

    let base_url = credentials::save(Some(&base_url), &token)?;
    Ok(json!({
        "base_url": base_url,
        "credential_store": "os_keychain",
        "identity": identity,
        "logged_in": true,
        "verified": true
    }))
}

fn parse_identity(value: Option<Value>) -> Result<Identity, Error> {
    let value = value.ok_or_else(|| Error::Config("the identity response was empty".into()))?;
    serde_json::from_value(value).map_err(Error::from)
}

fn login_failed(error: Error) -> Error {
    Error::LoginFailed(Box::new(error))
}

fn status(base_url: Option<&str>, provided_token: Option<&str>) -> Result<Value, Error> {
    let status = credentials::status(provided_token, base_url)?;
    let source = if provided_token.is_some() {
        "override"
    } else if status.authenticated {
        "keychain"
    } else {
        "none"
    };
    Ok(json!({
        "authenticated": status.authenticated,
        "base_url": status.base_url,
        "base_url_override": base_url.is_some(),
        "credential_override": provided_token.is_some(),
        "credential_source": source
    }))
}

fn contexts() -> Result<Value, Error> {
    let data: Vec<Value> = credentials::contexts()?
        .into_iter()
        .map(|context| {
            json!({
                "base_url": context.base_url,
                "active": context.active
            })
        })
        .collect();
    Ok(json!({ "data": data }))
}

fn switch(base_url: &str) -> Result<Value, Error> {
    let base_url = credentials::switch(base_url)?;
    Ok(json!({
        "base_url": base_url,
        "switched": true
    }))
}

fn logout(base_url: Option<&str>, environment_override: bool) -> Result<Value, Error> {
    let (base_url, deleted) = credentials::delete(base_url)?;
    Ok(json!({
        "base_url": base_url,
        "deleted": deleted,
        "environment_override": environment_override
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_output_only_contains_public_fields() {
        let identity = parse_identity(Some(json!({
            "user_id": "user-1",
            "token_id": "token-1",
            "scopes": ["models:read"],
            "unexpected_secret": "must-not-be-returned"
        })))
        .expect("valid identity");
        assert_eq!(
            json!(identity),
            json!({
                "user_id": "user-1",
                "token_id": "token-1",
                "scopes": ["models:read"]
            })
        );
    }
}
