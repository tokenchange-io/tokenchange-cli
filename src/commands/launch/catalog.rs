use std::collections::HashSet;

use reqwest::Method;
use serde::Deserialize;
use serde_json::Value;

use crate::cli::launch::LaunchArgs;
use crate::client::{ApiClient, RequestOptions};
use crate::config::normalize_base_url;
use crate::error::Error;

#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub id: String,
    #[serde(default)]
    pub owned_by: Option<String>,
}

#[derive(Debug)]
pub struct InferenceEndpoint {
    pub root: String,
    pub anthropic_base_url: String,
    pub openai_base_url: String,
    pub overrides_known_context: bool,
}

pub struct LaunchContext {
    pub key: String,
    pub anthropic_base_url: String,
    pub openai_base_url: String,
    pub initial_model: String,
    pub context_window: u32,
    pub models: Vec<Model>,
}

#[derive(Deserialize)]
struct ModelList {
    data: Vec<Model>,
}

pub fn inference_endpoint(
    args: &LaunchArgs,
    management_base_url: &str,
) -> Result<InferenceEndpoint, Error> {
    let default_root = default_inference_base_url(management_base_url).ok();
    let base_url = if let Some(inference_base_url) = &args.inference_base_url {
        inference_base_url.clone()
    } else if let Some(default) = &default_root {
        default.clone()
    } else {
        return Err(custom_inference_url_error(management_base_url));
    };
    let base_url = normalize_base_url(&base_url)?;
    let base_url = base_url.as_str().trim_end_matches('/');
    let anthropic_base_url = base_url.strip_suffix("/v1").unwrap_or(base_url).to_owned();
    let openai_base_url = if base_url.ends_with("/v1") {
        base_url.to_owned()
    } else {
        format!("{base_url}/v1")
    };
    let overrides_known_context = default_root
        .as_deref()
        .is_some_and(|default| default != anthropic_base_url);
    Ok(InferenceEndpoint {
        root: anthropic_base_url.clone(),
        anthropic_base_url,
        openai_base_url,
        overrides_known_context,
    })
}

fn default_inference_base_url(management_base_url: &str) -> Result<String, Error> {
    let management = normalize_base_url(management_base_url)?;
    let host = management.host_str().unwrap_or_default();
    if management.path() != "/" || management.port().is_some() || management.scheme() != "https" {
        return Err(custom_inference_url_error(management_base_url));
    }
    match host {
        "api.tokenchange.io" => Ok("https://inference.tokenchange.io".into()),
        "api.staging.tokenchange.io" | "staging-api.tokenchange.io" => {
            Ok("https://inference.staging.tokenchange.io".into())
        }
        _ => Err(custom_inference_url_error(management_base_url)),
    }
}

fn custom_inference_url_error(management_base_url: &str) -> Error {
    Error::Config(format!(
        "no inference endpoint is known for management context {management_base_url}; set TOKENCHANGE_INFERENCE_BASE_URL or pass --inference-base-url"
    ))
}

pub async fn discover(
    endpoint: &InferenceEndpoint,
    key: &str,
    requested_model: Option<&str>,
    context_window: u32,
    timeout: u64,
    options: RequestOptions<'_>,
) -> Result<LaunchContext, Error> {
    let client = ApiClient::new(&endpoint.root, key.to_owned(), timeout)?;
    let response = client
        .request(Method::GET, "/v1/models", &[], None, options)
        .await?
        .ok_or_else(|| Error::Config("the inference model list was empty".into()))?;
    let (models, initial_model) = select_models(response, requested_model)?;

    Ok(LaunchContext {
        key: key.to_owned(),
        anthropic_base_url: endpoint.anthropic_base_url.clone(),
        openai_base_url: endpoint.openai_base_url.clone(),
        initial_model,
        context_window,
        models,
    })
}

fn select_models(response: Value, requested: Option<&str>) -> Result<(Vec<Model>, String), Error> {
    let response: ModelList = serde_json::from_value(response)?;
    let mut seen = HashSet::new();
    let models: Vec<_> = response
        .data
        .into_iter()
        .filter(|model| {
            !model.id.is_empty()
                && model.id.trim() == model.id
                && !model.id.chars().any(char::is_control)
                && seen.insert(model.id.clone())
        })
        .collect();
    let Some(first) = models.first() else {
        return Err(Error::Config(
            "the inference API returned no models available to this key".into(),
        ));
    };

    let initial_model = if let Some(requested) = requested {
        if !models.iter().any(|model| model.id == requested) {
            return Err(Error::Config(format!(
                "model `{requested}` is not available to this inference key; omit --model to use the first model returned by /v1/models"
            )));
        }
        requested.to_owned()
    } else {
        first.id.clone()
    };
    Ok((models, initial_model))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn defaults_to_the_first_live_model_and_deduplicates_the_list() {
        let response = json!({"data": [
            {"id": "model/a", "owned_by": "provider-a"},
            {"id": "model/a"},
            {"id": "model/b"},
            {"id": ""},
            {"id": "model\ninjection"}
        ]});
        let (models, initial) = select_models(response, None).expect("valid catalog");
        let ids: Vec<_> = models.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(ids, ["model/a", "model/b"]);
        assert_eq!(initial, "model/a");
    }

    #[test]
    fn requires_an_explicit_starting_model_to_be_available() {
        let response = json!({"data": [{"id": "model/a"}]});
        let (_, initial) = select_models(response.clone(), Some("model/a")).expect("known model");
        assert_eq!(initial, "model/a");
        let error =
            select_models(response, Some("model/missing")).expect_err("unknown model should fail");
        assert!(error.to_string().contains("not available"));
    }

    #[test]
    fn rejects_an_empty_catalog() {
        let error =
            select_models(json!({"data": []}), None).expect_err("empty catalog should fail");
        assert!(error.to_string().contains("no models"));
    }

    #[test]
    fn inference_endpoint_follows_production_and_staging_management_contexts() {
        use crate::cli::launch::{DEFAULT_CONTEXT_WINDOW, LaunchAgent};

        let args = LaunchArgs {
            model: None,
            inference_key: None,
            inference_base_url: None,
            context_window: DEFAULT_CONTEXT_WINDOW,
            agent: LaunchAgent::Claude,
            args: Vec::new(),
        };
        for (management, expected) in [
            (
                "https://api.tokenchange.io",
                "https://inference.tokenchange.io/v1",
            ),
            (
                "https://api.staging.tokenchange.io/",
                "https://inference.staging.tokenchange.io/v1",
            ),
            (
                "https://staging-api.tokenchange.io",
                "https://inference.staging.tokenchange.io/v1",
            ),
        ] {
            let endpoint = inference_endpoint(&args, management).expect("known context");
            assert_eq!(endpoint.openai_base_url, expected);
        }
    }

    #[test]
    fn inference_endpoint_honors_explicit_urls_and_rejects_unknown_contexts() {
        use crate::cli::launch::{DEFAULT_CONTEXT_WINDOW, LaunchAgent};

        let mut args = LaunchArgs {
            model: None,
            inference_key: None,
            inference_base_url: Some("http://localhost:8080/custom/v1/".into()),
            context_window: DEFAULT_CONTEXT_WINDOW,
            agent: LaunchAgent::Claude,
            args: Vec::new(),
        };
        let endpoint = inference_endpoint(&args, "https://api.staging.tokenchange.io")
            .expect("explicit endpoint");
        assert_eq!(endpoint.root, "http://localhost:8080/custom");
        assert_eq!(endpoint.openai_base_url, "http://localhost:8080/custom/v1");
        assert_eq!(endpoint.anthropic_base_url, "http://localhost:8080/custom");
        assert!(endpoint.overrides_known_context);

        args.inference_base_url = Some("https://inference.staging.tokenchange.io/v1/".into());
        let matching = inference_endpoint(&args, "https://api.staging.tokenchange.io")
            .expect("matching explicit endpoint");
        assert_eq!(matching.root, "https://inference.staging.tokenchange.io");
        assert!(!matching.overrides_known_context);

        args.inference_base_url = None;
        let error = inference_endpoint(&args, "http://localhost:8080")
            .expect_err("unknown endpoint should require configuration");
        assert!(error.to_string().contains("--inference-base-url"));
    }

    #[tokio::test]
    async fn discover_does_not_duplicate_v1_when_inference_base_url_ends_with_v1() {
        use wiremock::matchers::{bearer_token, method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        use crate::cli::launch::{DEFAULT_CONTEXT_WINDOW, LaunchAgent};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .and(bearer_token("ask_test"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "data": [{"id": "provider/model"}]
            })))
            .expect(1)
            .mount(&server)
            .await;

        let args = LaunchArgs {
            model: None,
            inference_key: Some("ask_test".into()),
            inference_base_url: Some(format!("{}/v1/", server.uri())),
            context_window: DEFAULT_CONTEXT_WINDOW,
            agent: LaunchAgent::Claude,
            args: Vec::new(),
        };
        let endpoint = inference_endpoint(&args, "https://api.tokenchange.io").expect("endpoint");
        let context = discover(
            &endpoint,
            "ask_test",
            None,
            args.context_window,
            35,
            RequestOptions::default(),
        )
        .await
        .expect("discover models");
        assert_eq!(context.initial_model, "provider/model");
        assert_eq!(context.context_window, DEFAULT_CONTEXT_WINDOW);
    }
}
