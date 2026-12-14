use std::ffi::OsString;
use std::fmt;

use clap::{Args, ValueEnum};

#[allow(clippy::doc_markdown)]
#[derive(Args)]
pub struct LaunchArgs {
    /// Starting TokenChange model slug. Defaults to the first model from /v1/models.
    #[arg(long, short = 'm', value_parser = valid_model)]
    pub model: Option<String>,

    /// Optional inference-key override. Otherwise reuse a keychain key, provisioning if needed.
    #[arg(long, env = "TOKENCHANGE_API_KEY", hide_env_values = true)]
    pub inference_key: Option<String>,

    /// Inference URL override. By default it follows the selected management context.
    #[arg(long, env = "TOKENCHANGE_INFERENCE_BASE_URL")]
    pub inference_base_url: Option<String>,

    /// Coding agent to launch.
    #[arg(value_enum)]
    pub agent: LaunchAgent,

    /// Arguments for the agent.
    #[arg(last = true, value_name = "CHILD_ARG", allow_hyphen_values = true)]
    pub args: Vec<OsString>,
}

impl fmt::Debug for LaunchArgs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LaunchArgs")
            .field("model", &self.model)
            .field(
                "inference_key",
                &self.inference_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("inference_base_url", &self.inference_base_url)
            .field("agent", &self.agent)
            .field("args", &self.args)
            .finish()
    }
}

#[allow(clippy::doc_markdown)]
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LaunchAgent {
    /// Anthropic Claude Code, using the Messages API.
    Claude,
    /// OpenAI Codex CLI, using the Responses API.
    Codex,
    /// OpenCode 2.x, using Chat Completions.
    #[value(name = "opencode", alias = "open-code")]
    OpenCode,
    /// Aider, using an OpenAI-compatible provider.
    Aider,
}

impl LaunchAgent {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::OpenCode => "opencode",
            Self::Aider => "aider",
        }
    }
}

fn valid_model(value: &str) -> Result<String, String> {
    if value.is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        Err(
            "must be a non-empty model slug without surrounding whitespace or control characters"
                .into(),
        )
    } else {
        Ok(value.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_models_without_allowing_trailing_argument_injection() {
        assert!(valid_model("provider/model").is_ok());
        assert!(valid_model("model with spaces").is_ok());
        assert!(valid_model("").is_err());
        assert!(valid_model(" model").is_err());
        assert!(valid_model("model\nignored=true").is_err());
    }
}
