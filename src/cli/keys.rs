use clap::{Args, Subcommand, ValueEnum};
use serde::Serialize;

use super::{ConfirmArgs, IdempotencyArgs, Page};

#[derive(Debug, Subcommand)]
pub enum KeysCommand {
    /// List active and expired inference keys. Revoked keys are omitted.
    List(Page),
    /// Get an inference key by ID. The secret is never returned.
    Get(KeyArgs),
    /// Create an inference key and show its secret once.
    Create(CreateKeyArgs),
    /// Rotate an inference key and show its new secret once.
    Rotate(KeyMutationArgs),
    /// Permanently revoke an inference key.
    Revoke(RevokeKeyArgs),
}

#[derive(Debug, Args)]
pub struct KeyArgs {
    /// Inference-key UUID.
    #[arg(value_name = "KEY_ID")]
    pub key_id: String,
}

#[derive(Debug, Args)]
pub struct KeyMutationArgs {
    #[command(flatten)]
    pub key: KeyArgs,

    #[command(flatten)]
    pub idempotency: IdempotencyArgs,
}

#[derive(Debug, Args)]
pub struct RevokeKeyArgs {
    #[command(flatten)]
    pub key: KeyArgs,

    #[command(flatten)]
    pub idempotency: IdempotencyArgs,

    #[command(flatten)]
    pub confirm: ConfirmArgs,
}

#[derive(Debug, Args)]
pub struct CreateKeyArgs {
    /// Human-readable key name, up to 128 bytes.
    #[arg(long, value_parser = valid_name)]
    pub name: String,

    /// Allow all endpoints or only the supplied endpoint IDs. Inferred when omitted.
    #[arg(long, value_enum)]
    pub scope: Option<KeyScope>,

    /// Restrict the key to an endpoint. Repeat or use comma-separated values.
    #[arg(
        long,
        value_name = "ENDPOINT_ID",
        value_delimiter = ',',
        num_args = 1,
        value_parser = valid_endpoint_id
    )]
    pub endpoint_id: Vec<String>,

    /// Expiry as an RFC3339 timestamp. Omit for no expiry.
    #[arg(long, value_name = "RFC3339")]
    pub expires_at: Option<String>,

    #[command(flatten)]
    pub idempotency: IdempotencyArgs,
}

#[derive(Debug, Clone, Copy, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum KeyScope {
    All,
    Endpoints,
}

impl CreateKeyArgs {
    #[must_use]
    pub fn body(&self) -> CreateKeyBody<'_> {
        CreateKeyBody {
            name: &self.name,
            scope: self.scope,
            endpoint_ids: &self.endpoint_id,
            expires_at: self.expires_at.as_deref(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CreateKeyBody<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<KeyScope>,
    endpoint_ids: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<&'a str>,
}

fn valid_endpoint_id(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("cannot be empty".into())
    } else if value.len() > 128 {
        Err("cannot exceed 128 bytes".into())
    } else {
        Ok(value.to_owned())
    }
}

fn valid_name(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("cannot be empty".into())
    } else if value.len() > 128 {
        Err("cannot exceed 128 bytes".into())
    } else {
        Ok(value.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_body_omits_dynamic_scope_and_expiry() {
        let args = CreateKeyArgs {
            name: "deploy".into(),
            scope: None,
            endpoint_id: vec!["endpoint-1".into()],
            expires_at: None,
            idempotency: IdempotencyArgs::default(),
        };
        assert_eq!(
            serde_json::to_value(args.body()).expect("body should serialize"),
            serde_json::json!({"name": "deploy", "endpoint_ids": ["endpoint-1"]})
        );
    }

    #[test]
    fn validates_names() {
        assert!(valid_name("deploy pipeline").is_ok());
        assert!(valid_name("  ").is_err());
        assert!(valid_name(&"a".repeat(129)).is_err());
    }
}
