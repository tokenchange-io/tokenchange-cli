pub mod auth;
pub mod billing;
pub mod keys;
pub mod models;
pub mod provider;
pub mod usage;

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use serde::Serialize;

pub use self::auth::AuthCommand;
pub use self::billing::BillingCommand;
pub use self::keys::KeysCommand;
pub use self::models::ModelsCommand;
pub use self::provider::ProviderCommand;
pub use self::usage::UsageCommand;

#[derive(Debug, Parser)]
#[command(
    name = "tokenchange",
    version,
    about = "Manage TokenChange from the command line",
    long_about = "A command-line interface for TokenChange.\n\
                  Authenticate with `tokenchange auth login` or TOKENCHANGE_API_TOKEN."
)]
pub struct Cli {
    /// API token. Overrides the token stored by `tokenchange auth login`.
    #[arg(
        long,
        env = "TOKENCHANGE_API_TOKEN",
        hide_env_values = true,
        global = true
    )]
    pub api_token: Option<String>,

    /// Server base URL. Defaults to the environment from the last successful login.
    #[arg(long, env = "TOKENCHANGE_BASE_URL", global = true)]
    pub base_url: Option<String>,

    /// Request timeout in seconds.
    #[arg(long, default_value_t = 35, value_parser = clap::value_parser!(u64).range(1..=300), global = true)]
    pub timeout: u64,

    /// Request ID to send as X-Request-Id.
    #[arg(long, value_parser = valid_request_id, global = true)]
    pub request_id: Option<String>,

    /// Emit JSON for scripting instead of human-readable output.
    #[arg(long, global = true)]
    pub json: bool,

    /// Emit one-line JSON. Requires --json.
    #[arg(long, requires = "json", global = true)]
    pub compact: bool,

    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    #[must_use]
    pub fn request_options(&self) -> crate::client::RequestOptions<'_> {
        crate::client::RequestOptions {
            request_id: self.request_id.as_deref(),
            idempotency_key: None,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Log in, inspect and switch base-URL contexts, or log out using the OS keychain.
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Check for updates or self-update from GitHub Releases.
    Update {
        /// Check for a newer release without installing it.
        #[arg(long)]
        check: bool,
    },
    /// Browse public models and their inference endpoints.
    Models {
        #[command(subcommand)]
        command: ModelsCommand,
    },
    /// Manage inference keys. Secrets are returned only by create and rotate.
    Keys {
        #[command(subcommand)]
        command: KeysCommand,
    },
    /// Read inference usage.
    Usage {
        #[command(subcommand)]
        command: UsageCommand,
    },
    /// Read credit balance and billing transactions.
    Billing {
        #[command(subcommand)]
        command: BillingCommand,
    },
    /// Manage your provider account's endpoints and view earnings.
    Provider {
        #[command(subcommand)]
        command: ProviderCommand,
    },
    /// Generate a shell completion script for your shell.
    Completions {
        /// Target shell.
        #[arg(value_enum)]
        shell: Shell,
    },
}

#[derive(Debug, Default, Clone, Args)]
pub struct IdempotencyArgs {
    /// Idempotency key with 1-255 visible ASCII characters and no spaces.
    #[arg(long, value_parser = valid_idempotency_key)]
    pub idempotency_key: Option<String>,
}

impl IdempotencyArgs {
    #[must_use]
    pub fn options<'a>(
        &'a self,
        base: crate::client::RequestOptions<'a>,
    ) -> crate::client::RequestOptions<'a> {
        crate::client::RequestOptions {
            idempotency_key: self.idempotency_key.as_deref(),
            ..base
        }
    }
}

#[derive(Debug, Default, Clone, Copy, Args)]
pub struct ConfirmArgs {
    /// Skip the confirmation prompt. Required for non-interactive use.
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, Clone, Copy, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
#[value(rename_all = "snake_case")]
pub enum Capability {
    Tools,
    StructuredOutput,
    Reasoning,
    Vision,
}

impl Capability {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::StructuredOutput => "structured_output",
            Self::Reasoning => "reasoning",
            Self::Vision => "vision",
        }
    }
}

#[derive(Debug, Default, Clone, Args)]
pub struct Page {
    /// Number of results per page, from 1 to 100. The API defaults to 20.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=100))]
    pub limit: Option<u8>,

    /// Cursor returned as `next_cursor` by the previous page.
    #[arg(long)]
    pub cursor: Option<String>,
}

impl Page {
    #[must_use]
    pub fn query(&self) -> Vec<(String, String)> {
        let mut query = Vec::new();
        if let Some(limit) = self.limit {
            query.push(("limit".into(), limit.to_string()));
        }
        if let Some(cursor) = &self.cursor {
            query.push(("cursor".into(), cursor.clone()));
        }
        query
    }
}

fn valid_request_id(value: &str) -> Result<String, String> {
    if (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        Ok(value.to_owned())
    } else {
        Err("must be 1-128 letters, digits, '-', '_' or '.'".into())
    }
}

fn valid_idempotency_key(value: &str) -> Result<String, String> {
    if (1..=255).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_graphic()) {
        Ok(value.to_owned())
    } else {
        Err("must be 1-255 visible ASCII characters without spaces".into())
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn clap_command_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn compact_requires_json() {
        assert!(Cli::try_parse_from(["tokenchange", "--compact", "models", "list"]).is_err());
        assert!(
            Cli::try_parse_from(["tokenchange", "--compact", "--json", "models", "list"]).is_ok()
        );
    }

    #[test]
    fn page_serializes_only_present_values() {
        let page = Page {
            limit: Some(50),
            cursor: None,
        };
        assert_eq!(page.query(), vec![("limit".into(), "50".into())]);
    }

    #[test]
    fn validates_request_ids() {
        assert!(valid_request_id("deploy_2026.12-1").is_ok());
        assert!(valid_request_id("contains spaces").is_err());
        assert!(valid_request_id(&"a".repeat(129)).is_err());
    }

    #[test]
    fn validates_idempotency_keys() {
        assert!(valid_idempotency_key("deploy-key-123").is_ok());
        assert!(valid_idempotency_key("deploy key 123").is_err());
        assert!(valid_idempotency_key("").is_err());
        assert!(valid_idempotency_key("line\nbreak").is_err());
    }
}
