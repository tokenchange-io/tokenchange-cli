pub mod auth;
pub mod billing;
pub mod keys;
pub mod launch;
pub mod models;
pub mod provider;
pub mod usage;

use std::fmt;

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use serde::Serialize;

pub use self::auth::AuthCommand;
pub use self::billing::BillingCommand;
pub use self::keys::KeysCommand;
pub use self::launch::LaunchArgs;
pub use self::models::ModelsCommand;
pub use self::provider::ProviderCommand;
pub use self::usage::UsageCommand;

#[derive(Parser)]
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

impl fmt::Debug for Cli {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Cli")
            .field("api_token", &self.api_token.as_ref().map(|_| "[REDACTED]"))
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("request_id", &self.request_id)
            .field("json", &self.json)
            .field("compact", &self.compact)
            .field("command", &self.command)
            .finish()
    }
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

#[allow(clippy::doc_markdown)]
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
    /// Launch a coding agent on TokenChange for this process only.
    Launch(LaunchArgs),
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
    Uncensored,
}

impl Capability {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::StructuredOutput => "structured_output",
            Self::Reasoning => "reasoning",
            Self::Vision => "vision",
            Self::Uncensored => "uncensored",
        }
    }
}

#[allow(clippy::doc_markdown)]
#[derive(Debug, Default, Clone, Args)]
pub struct Page {
    /// Number of results per page, from 1 to 100. The API defaults to 20.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=100))]
    pub limit: Option<u8>,

    /// Cursor returned as next_cursor by the previous page.
    #[arg(long, value_parser = valid_non_empty)]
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

pub(crate) fn valid_resource_id(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        return Err("cannot be empty".into());
    }
    if value.trim() != value || value.chars().any(char::is_control) {
        return Err("cannot contain surrounding whitespace or control characters".into());
    }
    if matches!(value, "." | "..") {
        return Err("cannot be '.' or '..'".into());
    }
    if value.len() > 128 {
        return Err("cannot exceed 128 bytes".into());
    }
    Ok(value.to_owned())
}

pub(crate) fn valid_non_empty(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("cannot be empty".into())
    } else if value.chars().any(char::is_control) {
        Err("cannot contain control characters".into())
    } else {
        Ok(value.to_owned())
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
    fn launch_preserves_agent_arguments_after_the_separator() {
        let cli = Cli::try_parse_from([
            "tokenchange",
            "launch",
            "--model",
            "provider/model",
            "--inference-key",
            "ask_test",
            "opencode",
            "--",
            "run",
            "--model",
            "native-model",
            "two words",
        ])
        .expect("valid launch arguments");

        let Command::Launch(launch) = cli.command else {
            panic!("expected launch command");
        };
        assert!(matches!(launch.agent, launch::LaunchAgent::OpenCode));
        assert_eq!(launch.model.as_deref(), Some("provider/model"));
        assert_eq!(launch.args, ["run", "--model", "native-model", "two words"]);
    }

    #[test]
    fn launch_defaults_context_window_to_512k_and_accepts_an_override() {
        let cli = Cli::try_parse_from(["tokenchange", "launch", "claude"])
            .expect("valid default launch arguments");
        let Command::Launch(launch) = cli.command else {
            panic!("expected launch command");
        };
        assert_eq!(launch.context_window, 524_288);
        assert_eq!(launch.context_window, launch::DEFAULT_CONTEXT_WINDOW);

        let cli =
            Cli::try_parse_from(["tokenchange", "launch", "--context-window", "256K", "codex"])
                .expect("valid context-window override");
        let Command::Launch(launch) = cli.command else {
            panic!("expected launch command");
        };
        assert_eq!(launch.context_window, 262_144);

        assert!(
            Cli::try_parse_from(["tokenchange", "launch", "--context-window", "0", "aider"])
                .is_err()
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

    #[test]
    fn validates_resource_ids_against_empty_and_dot_segments() {
        assert!(valid_resource_id("model-1").is_ok());
        assert!(valid_resource_id("anthropic/claude-sonnet").is_ok());
        for bad in ["", "  ", ".", "..", " model-1", "model\n1"] {
            assert!(valid_resource_id(bad).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn cli_debug_redacts_secrets() {
        let cli = Cli::try_parse_from([
            "tokenchange",
            "--api-token",
            "tcg_top_secret",
            "launch",
            "--inference-key",
            "ask_top_secret",
            "claude",
        ])
        .expect("parse");
        let rendered = format!("{cli:?}");
        assert!(!rendered.contains("tcg_top_secret"));
        assert!(!rendered.contains("ask_top_secret"));
        assert!(rendered.contains("[REDACTED]"));
    }
}
