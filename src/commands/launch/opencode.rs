use std::ffi::OsString;

use serde_json::{Map, Value, json};

use super::agents::LaunchPlan;
use super::catalog::LaunchContext;
#[cfg(test)]
use super::catalog::Model;

pub fn plan(context: &LaunchContext, forwarded: &[OsString]) -> LaunchPlan {
    let mut plan = LaunchPlan::new("opencode", &context.key);
    // OpenCode 2's shared background server does not reliably inherit launch configuration.
    plan.args.push(OsString::from("--standalone"));
    let overlay = overlay(context);
    plan.env("OPENCODE_CONFIG_CONTENT", overlay.to_string());
    plan.args.extend_from_slice(forwarded);
    plan
}

fn overlay(context: &LaunchContext) -> Value {
    let provider_name = "tokenchange";
    let models: Map<String, Value> = context
        .models
        .iter()
        .map(|model| {
            (
                model.id.clone(),
                json!({
                    "name": model.id,
                    "limit": { "context": context.context_window }
                }),
            )
        })
        .collect();
    json!({
        "$schema": "https://opencode.ai/config.json",
        "model": format!("{provider_name}/{}", context.initial_model),
        "providers": {
            provider_name: {
                "name": "TokenChange",
                "env": ["TOKENCHANGE_API_KEY"],
                "package": "@opencode/ai/providers/openai-compatible",
                "settings": {
                    "baseURL": context.openai_base_url,
                    "apiKey": "{env:TOKENCHANGE_API_KEY}"
                },
                "models": Value::Object(models)
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str) -> Model {
        Model {
            id: id.into(),
            owned_by: None,
        }
    }

    #[test]
    fn overlay_contains_every_live_model_for_the_opencode_picker() {
        let context = LaunchContext {
            key: "ask_test".into(),
            anthropic_base_url: "https://inference.example".into(),
            openai_base_url: "https://inference.example/v1".into(),
            initial_model: "model/a".into(),
            context_window: 524_288,
            models: vec![model("model/a"), model("model/b")],
        };
        let config = overlay(&context);
        assert_eq!(config["model"], "tokenchange/model/a");
        assert_eq!(
            config["providers"]["tokenchange"]["package"],
            "@opencode/ai/providers/openai-compatible"
        );
        assert_eq!(
            config["providers"]["tokenchange"]["models"]["model/a"]["name"],
            "model/a"
        );
        assert_eq!(
            config["providers"]["tokenchange"]["models"]["model/a"]["limit"]["context"],
            524_288
        );
        assert_eq!(
            config["providers"]["tokenchange"]["models"]["model/b"]["name"],
            "model/b"
        );
        assert_eq!(
            config["providers"]["tokenchange"]["models"]["model/b"]["limit"]["context"],
            524_288
        );
        assert!(config.get("provider").is_none());
        assert!(config.get("enabled_providers").is_none());
    }
}
