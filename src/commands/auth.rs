use std::io::{self, Write};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RevokeOutcome {
    Revoked,
    AlreadyMissing,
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
        AuthCommand::Logout { force } => {
            logout(base_url, provided_token, timeout, options, *force).await
        }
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
        None => prompt_token()?,
    };

    let client = ApiClient::new(&base_url, token.clone(), timeout).map_err(login_failed)?;
    let identity = client
        .request(Method::GET, "/v1/me", &[], None, options)
        .await
        .map_err(login_failed)?;
    let identity = parse_identity(identity).map_err(login_failed)?;

    // Drop any cached launcher key that belonged to a different user (or an untracked legacy login)
    // so re-logging in as another account can never silently bill the previous account.
    if let Ok(Some(stored_launcher_key)) = credentials::load_inference_key(&base_url)
        && stored_launcher_key.user_id.as_deref() != Some(identity.user_id.as_str())
    {
        let _ = credentials::delete_inference_key(&base_url);
    }

    let base_url = credentials::save(Some(&base_url), &token)?;
    Ok(json!({
        "base_url": base_url,
        "credential_store": "os_keychain",
        "identity": identity,
        "logged_in": true,
        "verified": true
    }))
}

fn prompt_token() -> Result<String, Error> {
    let mut stderr = io::stderr().lock();
    write!(stderr, "TokenChange API token: ")
        .and_then(|()| stderr.flush())
        .map_err(|error| Error::Config(format!("could not prompt for the API token: {error}")))?;
    drop(stderr);
    rpassword::read_password()
        .map_err(|error| Error::Config(format!("could not read the API token: {error}")))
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

async fn logout(
    base_url: Option<&str>,
    provided_token: Option<&str>,
    timeout: u64,
    options: RequestOptions<'_>,
    force: bool,
) -> Result<Value, Error> {
    let base_url = credentials::selected_base_url(base_url)?;
    let launcher_key = match credentials::load_inference_key(&base_url) {
        Ok(key) => key,
        Err(error) if force => {
            eprintln!(
                "warning: ignoring unreadable stored launcher key during --force logout: {error}"
            );
            None
        }
        Err(error) => return Err(Error::LogoutFailed(Box::new(error))),
    };

    let inference_key_revoked = if let Some(launcher_key) = launcher_key {
        let result = async {
            let management =
                credentials::resolve(provided_token.map(ToOwned::to_owned), Some(&base_url))
                    .map_err(|error| Error::LogoutFailed(Box::new(error)))?;
            let client = ApiClient::new(&management.base_url, management.token, timeout)
                .map_err(|error| Error::LogoutFailed(Box::new(error)))?;
            revoke_inference_key(&client, &launcher_key.id, options).await
        }
        .await;
        match result {
            Ok(RevokeOutcome::Revoked) => true,
            Ok(RevokeOutcome::AlreadyMissing) => false,
            Err(error) if force => {
                eprintln!(
                    "warning: could not revoke launcher key `{}` remotely ({error}); removing local credentials because --force was set",
                    launcher_key.id
                );
                false
            }
            Err(error) => return Err(error),
        }
    } else {
        false
    };

    let (base_url, deleted) = credentials::delete(Some(&base_url))?;
    Ok(json!({
        "base_url": base_url,
        "deleted": deleted,
        "environment_override": provided_token.is_some(),
        "inference_key_revoked": inference_key_revoked
    }))
}

async fn revoke_inference_key(
    client: &ApiClient,
    key_id: &str,
    options: RequestOptions<'_>,
) -> Result<RevokeOutcome, Error> {
    let path = format!("/v1/keys/{}/revoke", super::segment(key_id));
    match client
        .request(Method::POST, &path, &[], None, options)
        .await
    {
        Ok(_) => Ok(RevokeOutcome::Revoked),
        Err(Error::Api(error)) if error.status == reqwest::StatusCode::NOT_FOUND => {
            Ok(RevokeOutcome::AlreadyMissing)
        }
        Err(error) => Err(Error::LogoutFailed(Box::new(error))),
    }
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

    #[tokio::test]
    async fn logout_revocation_distinguishes_revoked_and_already_missing_keys() {
        use wiremock::matchers::{bearer_token, method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/keys/key-1/revoke"))
            .and(bearer_token("tcg_management"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "key-1"})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/keys/missing/revoke"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "error": {"type": "not_found", "code": "not_found", "message": "missing"}
            })))
            .expect(1)
            .mount(&server)
            .await;
        let client = ApiClient::new(&server.uri(), "tcg_management".into(), 35).expect("client");

        assert_eq!(
            revoke_inference_key(&client, "key-1", RequestOptions::default())
                .await
                .expect("revoke key"),
            RevokeOutcome::Revoked
        );
        assert_eq!(
            revoke_inference_key(&client, "missing", RequestOptions::default())
                .await
                .expect("ignore already missing key"),
            RevokeOutcome::AlreadyMissing
        );
    }

    #[tokio::test]
    async fn failed_logout_revocation_preserves_the_original_error_category() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/keys/key-1/revoke"))
            .respond_with(ResponseTemplate::new(503).set_body_json(json!({
                "error": {"type": "api_error", "code": "unavailable", "message": "try later"}
            })))
            .expect(1)
            .mount(&server)
            .await;
        let client = ApiClient::new(&server.uri(), "tcg_management".into(), 35).expect("client");

        let error = revoke_inference_key(&client, "key-1", RequestOptions::default())
            .await
            .expect_err("server error should fail");
        assert!(
            error
                .to_string()
                .contains("local credentials were not changed")
        );
        assert_eq!(
            format!("{:?}", error.exit_code()),
            format!("{:?}", std::process::ExitCode::from(8))
        );
    }
}
