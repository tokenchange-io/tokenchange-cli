use std::ffi::OsString;
use std::fmt;

use clap::{Args, ValueEnum};

/// Default context window assumed by launched coding agents: 512K tokens.
pub const DEFAULT_CONTEXT_WINDOW: u32 = 512 * 1024;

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

    /// Context window in tokens assumed by the launched agent. Defaults to 512K (524288);
    /// supports K and M suffixes such as 512K or 1M.
    #[arg(
        long,
        value_name = "TOKENS",
        default_value_t = DEFAULT_CONTEXT_WINDOW,
        value_parser = parse_context_window
    )]
    pub context_window: u32,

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
            .field("context_window", &self.context_window)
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

fn parse_context_window(value: &str) -> Result<u32, String> {
    let (digits, multiplier) = match value.as_bytes().last() {
        Some(b'k' | b'K') => (&value[..value.len() - 1], 1024_u64),
        Some(b'm' | b'M') => (&value[..value.len() - 1], 1024_u64 * 1024),
        _ => (value, 1_u64),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(
            "must be a positive token count, optionally with a K or M suffix (for example 524288 or 512K)"
                .into(),
        );
    }
    let count = digits
        .parse::<u64>()
        .ok()
        .and_then(|count| count.checked_mul(multiplier))
        .and_then(|tokens| u32::try_from(tokens).ok())
        .filter(|tokens| *tokens > 0)
        .ok_or_else(|| {
            "must be a positive token count between 1 and 4294967295 (for example 524288 or 512K)"
                .to_owned()
        })?;
    Ok(count)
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

    #[test]
    fn parses_context_windows_with_optional_binary_suffixes() {
        assert_eq!(parse_context_window("524288"), Ok(524_288));
        assert_eq!(parse_context_window("512K"), Ok(524_288));
        assert_eq!(parse_context_window("512k"), Ok(524_288));
        assert_eq!(parse_context_window("1M"), Ok(1_048_576));
        for invalid in [
            "",
            "0",
            "0K",
            "-1",
            "512KB",
            "512 K",
            " 512K",
            "context",
            "4294967296",
            "4096M",
        ] {
            assert!(
                parse_context_window(invalid).is_err(),
                "{invalid:?} should fail"
            );
        }
    }
}
