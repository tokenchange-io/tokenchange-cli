use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use crate::client::{ApiClient, RequestOptions};
use crate::credentials::{InferenceKey, ResolvedCredentials};
use crate::error::Error;

pub const LAUNCHER_KEY_NAME: &str = "tokenchange-launcher-key";

#[derive(Deserialize)]
struct Identity {
    user_id: String,
    scopes: Vec<String>,
}

#[derive(Deserialize)]
struct CreatedKeyData {
    id: String,
}

#[derive(Deserialize)]
struct CreatedKey {
    key: CreatedKeyData,
    secret: String,
}

pub async fn provision(
    management: &ResolvedCredentials,
    inference_root: &str,
    timeout: u64,
    options: RequestOptions<'_>,
) -> Result<InferenceKey, Error> {
    let client = ApiClient::new(&management.base_url, management.token.clone(), timeout)?;
    let identity: Identity = client
        .request(Method::GET, "/v1/me", &[], None, options)
        .await?
        .map(serde_json::from_value)
        .transpose()?
        .ok_or_else(|| Error::Config("the identity response was empty".into()))?;
    require_create_scope(&identity.scopes)?;

    let created: CreatedKey = client
        .request(
            Method::POST,
            "/v1/keys",
            &[],
            Some(json!({
                "name": LAUNCHER_KEY_NAME,
                "scope": "all"
            })),
            options,
        )
        .await?
        .map(serde_json::from_value)
        .transpose()?
        .ok_or_else(|| Error::Config("the create-key response was empty".into()))?;
    if created.key.id.trim().is_empty()
        || created.secret.trim().is_empty()
        || created.key.id.chars().any(char::is_control)
        || created.secret.chars().any(char::is_control)
    {
        return Err(Error::Config(
            "the inference API returned an invalid launcher key".into(),
        ));
    }
    Ok(InferenceKey {
        id: created.key.id,
        secret: created.secret,
        user_id: Some(identity.user_id),
        inference_base_url: Some(inference_root.to_owned()),
    })
}

pub async fn best_effort_revoke(
    management: &ResolvedCredentials,
    key_id: &str,
    timeout: u64,
    options: RequestOptions<'_>,
) {
    let Ok(client) = ApiClient::new(&management.base_url, management.token.clone(), timeout) else {
        return;
    };
    let path = format!("/v1/keys/{}/revoke", crate::commands::segment(key_id));
    let _ = client
        .request(Method::POST, &path, &[], None, options)
        .await;
}

fn require_create_scope(scopes: &[String]) -> Result<(), Error> {
    if scopes.iter().any(|scope| scope == "keys:write") {
        return Ok(());
    }
    Err(Error::Config(
        "automatic launcher-key provisioning requires the keys:write scope; log in again with a management API token that has keys:write, or set TOKENCHANGE_API_KEY explicitly"
            .into(),
    ))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{bearer_token, body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    #[tokio::test]
    async fn creates_a_scoped_launcher_key_after_validating_management_identity() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/me"))
            .and(bearer_token("tcg_management"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "user_id": "user-1",
                "token_id": "token-1",
                "scopes": ["models:read", "keys:write"]
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/keys"))
            .and(bearer_token("tcg_management"))
            .and(body_json(json!({
                "name": "tokenchange-launcher-key",
                "scope": "all"
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({
                "key": {"id": "key-1"},
                "secret": "ask_generated"
            })))
            .expect(1)
            .mount(&server)
            .await;
        let management = ResolvedCredentials {
            base_url: server.uri(),
            token: "tcg_management".into(),
        };

        let key = provision(
            &management,
            "https://inference.tokenchange.io",
            35,
            RequestOptions::default(),
        )
        .await
        .expect("provision launcher key");
        assert_eq!(key.id, "key-1");
        assert_eq!(key.secret, "ask_generated");
        assert_eq!(key.user_id.as_deref(), Some("user-1"));
        assert_eq!(
            key.inference_base_url.as_deref(),
            Some("https://inference.tokenchange.io")
        );
    }

    #[tokio::test]
    async fn refuses_to_create_a_key_without_keys_write() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/me"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "user_id": "user-1",
                "token_id": "token-1",
                "scopes": ["models:read"]
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/keys"))
            .respond_with(ResponseTemplate::new(201))
            .expect(0)
            .mount(&server)
            .await;
        let management = ResolvedCredentials {
            base_url: server.uri(),
            token: "tcg_management".into(),
        };

        let Err(error) = provision(
            &management,
            "https://inference.tokenchange.io",
            35,
            RequestOptions::default(),
        )
        .await
        else {
            panic!("missing scope should fail")
        };
        assert!(error.to_string().contains("keys:write"));
        assert!(error.to_string().contains("TOKENCHANGE_API_KEY"));
    }
}
