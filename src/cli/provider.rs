use std::fmt;

use clap::{Args, Subcommand};
use serde::Serialize;
use url::Url;

use super::{Capability, ConfirmArgs, IdempotencyArgs, Page, valid_resource_id};

pub const PROVIDER_BEARER_TOKEN_ENV: &str = "TOKENCHANGE_PROVIDER_BEARER_TOKEN";

#[derive(Debug, Subcommand)]
pub enum ProviderCommand {
    /// Get your provider account and endpoint quota.
    Account,
    /// View settled provider earnings. The default range is 30 days.
    Earnings(EarningsArgs),
    /// Manage provider inference endpoints.
    Endpoints {
        #[command(subcommand)]
        command: Box<ProviderEndpointsCommand>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ProviderEndpointsCommand {
    /// List your non-retired endpoints, newest first.
    List(ListProviderEndpointsArgs),
    /// Get your endpoint with validation and price-change details.
    Get(EndpointArgs),
    /// Create an endpoint. It starts pending operator approval.
    Create(CreateEndpointArgs),
    /// Fully replace an endpoint's editable configuration.
    Update(UpdateEndpointArgs),
    /// Soft-retire an endpoint.
    Delete(DeleteEndpointArgs),
    /// Pause an active endpoint.
    Pause(EndpointMutationArgs),
    /// Resume a paused endpoint.
    Resume(EndpointMutationArgs),
    /// Withdraw a pending endpoint price change.
    WithdrawPriceChange(EndpointMutationArgs),
    /// List validation runs for one of your endpoints.
    Validations(ValidationsArgs),
}

#[derive(Debug, Args)]
pub struct EndpointArgs {
    /// Endpoint UUID.
    #[arg(value_name = "ENDPOINT_ID", value_parser = valid_resource_id)]
    pub endpoint_id: String,
}

#[derive(Debug, Args)]
pub struct EndpointMutationArgs {
    #[command(flatten)]
    pub endpoint: EndpointArgs,

    #[command(flatten)]
    pub idempotency: IdempotencyArgs,
}

#[derive(Debug, Args)]
pub struct DeleteEndpointArgs {
    #[command(flatten)]
    pub endpoint: EndpointArgs,

    #[command(flatten)]
    pub confirm: ConfirmArgs,
}

#[derive(Debug, Args)]
pub struct EarningsArgs {
    /// Number of days to include, from 1 to 365. The API defaults to 30.
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..=365))]
    pub days: Option<u16>,
}

#[derive(Debug, Args)]
pub struct ListProviderEndpointsArgs {
    #[command(flatten)]
    pub page: Page,

    /// Filter endpoints by model UUID.
    #[arg(long, value_parser = valid_resource_id)]
    pub model_id: Option<String>,
}

impl ListProviderEndpointsArgs {
    #[must_use]
    pub fn query(&self) -> Vec<(String, String)> {
        let mut query = self.page.query();
        if let Some(model_id) = &self.model_id {
            query.push(("model_id".into(), model_id.clone()));
        }
        query
    }
}

#[allow(clippy::doc_markdown)]
#[derive(Debug, Args)]
pub struct ValidationsArgs {
    /// Endpoint UUID.
    #[arg(value_name = "ENDPOINT_ID", value_parser = valid_resource_id)]
    pub endpoint_id: String,

    #[command(flatten)]
    pub page: Page,

    /// Filter by validation suite, such as protocol or tool_eval.
    #[arg(long, value_parser = valid_suite)]
    pub suite: Option<String>,
}

impl ValidationsArgs {
    #[must_use]
    pub fn query(&self) -> Vec<(String, String)> {
        let mut query = self.page.query();
        if let Some(suite) = &self.suite {
            query.push(("suite".into(), suite.clone()));
        }
        query
    }
}

#[allow(clippy::doc_markdown)]
#[derive(Args)]
pub struct CreateEndpointArgs {
    /// Catalog model UUID.
    #[arg(long, value_parser = valid_resource_id)]
    pub model_id: String,

    /// Public HTTPS base URL for the upstream model endpoint.
    #[arg(long, value_parser = valid_https_url)]
    pub url: String,

    /// Upstream bearer token. Prefer TOKENCHANGE_PROVIDER_BEARER_TOKEN.
    #[arg(
        long,
        env = PROVIDER_BEARER_TOKEN_ENV,
        hide_env_values = true,
        value_parser = valid_bearer_token
    )]
    pub bearer_token: String,

    #[command(flatten)]
    pub pricing: PricingArgs,

    /// Maximum concurrent inference slots, from 1 to 64.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=64))]
    pub slots: u8,

    #[command(flatten)]
    pub options: EndpointOptionsArgs,

    #[command(flatten)]
    pub idempotency: IdempotencyArgs,
}

impl fmt::Debug for CreateEndpointArgs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CreateEndpointArgs")
            .field("model_id", &self.model_id)
            .field("url", &self.url)
            .field("bearer_token", &"[REDACTED]")
            .field("pricing", &self.pricing)
            .field("slots", &self.slots)
            .field("options", &self.options)
            .field("idempotency", &self.idempotency)
            .finish()
    }
}

#[allow(clippy::doc_markdown)]
#[derive(Args)]
pub struct UpdateEndpointArgs {
    /// Endpoint UUID.
    #[arg(value_name = "ENDPOINT_ID", value_parser = valid_resource_id)]
    pub endpoint_id: String,

    /// Public HTTPS base URL for the upstream model endpoint.
    #[arg(long, value_parser = valid_https_url)]
    pub url: String,

    /// New upstream bearer token. Omit to preserve the current token.
    #[arg(long, value_parser = valid_bearer_token, conflicts_with = "bearer_token_from_env")]
    pub bearer_token: Option<String>,

    /// Read the new upstream bearer token from TOKENCHANGE_PROVIDER_BEARER_TOKEN.
    #[arg(long)]
    pub bearer_token_from_env: bool,

    #[command(flatten)]
    pub pricing: PricingArgs,

    /// Maximum concurrent inference slots, from 1 to 64.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=64))]
    pub slots: u8,

    #[command(flatten)]
    pub options: EndpointOptionsArgs,
}

impl fmt::Debug for UpdateEndpointArgs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UpdateEndpointArgs")
            .field("endpoint_id", &self.endpoint_id)
            .field("url", &self.url)
            .field(
                "bearer_token",
                &self.bearer_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("bearer_token_from_env", &self.bearer_token_from_env)
            .field("pricing", &self.pricing)
            .field("slots", &self.slots)
            .field("options", &self.options)
            .finish()
    }
}

#[derive(Debug, Args)]
pub struct PricingArgs {
    /// USD per million input tokens as an unsigned decimal string.
    #[arg(long, value_name = "DECIMAL", value_parser = valid_price)]
    pub input_per_million: String,

    /// USD per million output tokens as an unsigned decimal string.
    #[arg(long, value_name = "DECIMAL", value_parser = valid_price)]
    pub output_per_million: String,

    /// USD per million cached input tokens as an unsigned decimal string.
    #[arg(long, value_name = "DECIMAL", value_parser = valid_price)]
    pub cached_per_million: String,
}

#[derive(Debug, Args)]
pub struct EndpointOptionsArgs {
    /// Upstream model name. Omit to use the catalog model slug.
    #[arg(long, value_parser = valid_upstream_model_name)]
    pub upstream_model_name: Option<String>,

    /// Advertised context-window size. Zero means unspecified.
    #[arg(long, value_parser = clap::value_parser!(i32).range(0..))]
    pub context_window: Option<i32>,

    /// Quantization label, up to 64 bytes. Omit to clear it on update.
    #[arg(long, value_parser = valid_quantization)]
    pub quantization: Option<String>,

    /// Supported capability. Repeat or use comma-separated values.
    #[arg(long, value_enum, value_delimiter = ',', num_args = 1)]
    pub capability: Vec<Capability>,
}

impl CreateEndpointArgs {
    #[must_use]
    pub fn body(&self) -> CreateEndpointBody<'_> {
        CreateEndpointBody {
            model_id: &self.model_id,
            url: &self.url,
            bearer_token: &self.bearer_token,
            upstream_model_name: self.options.upstream_model_name.as_deref(),
            pricing: self.pricing.body(),
            slots: self.slots,
            context_window: self.options.context_window,
            quantization: self.options.quantization.as_deref(),
            capabilities: self.options.capability_names(),
        }
    }
}

impl UpdateEndpointArgs {
    #[must_use]
    pub fn body<'a>(&'a self, resolved_bearer_token: Option<&'a str>) -> UpdateEndpointBody<'a> {
        UpdateEndpointBody {
            url: &self.url,
            bearer_token: resolved_bearer_token,
            upstream_model_name: self.options.upstream_model_name.as_deref(),
            pricing: self.pricing.body(),
            slots: self.slots,
            context_window: self.options.context_window,
            quantization: self.options.quantization.as_deref(),
            capabilities: self.options.capability_names(),
        }
    }

    /// Resolve an explicit bearer token from `--bearer-token` or `--bearer-token-from-env`.
    ///
    /// # Errors
    ///
    /// Returns an error when `--bearer-token-from-env` is set but the environment variable is
    /// missing or invalid.
    pub fn resolve_bearer_token(&self) -> Result<Option<String>, String> {
        if let Some(token) = &self.bearer_token {
            return Ok(Some(token.clone()));
        }
        if self.bearer_token_from_env {
            let value = std::env::var(PROVIDER_BEARER_TOKEN_ENV).map_err(|_| {
                format!("--bearer-token-from-env requires {PROVIDER_BEARER_TOKEN_ENV} to be set")
            })?;
            return valid_bearer_token(&value).map(Some);
        }
        Ok(None)
    }
}

impl PricingArgs {
    fn body(&self) -> PricingBody<'_> {
        PricingBody {
            input_per_million: &self.input_per_million,
            output_per_million: &self.output_per_million,
            cached_per_million: &self.cached_per_million,
        }
    }
}

impl EndpointOptionsArgs {
    fn capability_names(&self) -> Vec<&'static str> {
        let mut names = Vec::with_capacity(self.capability.len());
        for capability in &self.capability {
            let name = capability.as_str();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }
}

#[derive(Debug, Serialize)]
pub struct CreateEndpointBody<'a> {
    model_id: &'a str,
    url: &'a str,
    bearer_token: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    upstream_model_name: Option<&'a str>,
    pricing: PricingBody<'a>,
    slots: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    context_window: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantization: Option<&'a str>,
    capabilities: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct UpdateEndpointBody<'a> {
    url: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    bearer_token: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    upstream_model_name: Option<&'a str>,
    pricing: PricingBody<'a>,
    slots: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    context_window: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantization: Option<&'a str>,
    capabilities: Vec<&'static str>,
}

#[allow(clippy::struct_field_names)]
#[derive(Debug, Serialize)]
struct PricingBody<'a> {
    input_per_million: &'a str,
    output_per_million: &'a str,
    cached_per_million: &'a str,
}

fn valid_https_url(value: &str) -> Result<String, String> {
    if value.len() > 2000 {
        return Err("cannot exceed 2000 bytes".into());
    }
    let url = Url::parse(value).map_err(|error| format!("must be an absolute URL: {error}"))?;
    if url.scheme() != "https" {
        return Err("must use HTTPS".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("cannot contain a username or password".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("cannot contain a query or fragment".into());
    }
    if url.host_str().is_none() {
        return Err("must contain a host".into());
    }
    Ok(value.to_owned())
}

fn valid_bearer_token(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("cannot be empty".into())
    } else if value.len() > 4096 {
        Err("cannot exceed 4096 bytes".into())
    } else {
        Ok(value.to_owned())
    }
}

fn valid_upstream_model_name(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("cannot be empty".into())
    } else if value.len() > 256 {
        Err("cannot exceed 256 bytes".into())
    } else {
        Ok(value.to_owned())
    }
}

fn valid_quantization(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("cannot be empty".into())
    } else if value.len() > 64 {
        Err("cannot exceed 64 bytes".into())
    } else {
        Ok(value.to_owned())
    }
}

fn valid_price(value: &str) -> Result<String, String> {
    let value = value.trim();
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or_default();
    let fractional = parts.next();
    if value.is_empty()
        || parts.next().is_some()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fractional.is_some_and(|part| !part.bytes().all(|byte| byte.is_ascii_digit()))
        || (whole.is_empty() && fractional.unwrap_or_default().is_empty())
    {
        return Err("must be an unsigned decimal number without an exponent".into());
    }
    if value.len() > 32 {
        return Err("cannot exceed 32 bytes".into());
    }
    let whole_trimmed = whole.trim_start_matches('0');
    let whole_value = if whole_trimmed.is_empty() {
        0_u64
    } else {
        whole_trimmed
            .parse::<u64>()
            .map_err(|_| "must be between 0 and 10000".to_owned())?
    };
    let has_nonzero_fraction = fractional.is_some_and(|part| part.bytes().any(|byte| byte != b'0'));
    if whole_value > 10_000 || (whole_value == 10_000 && has_nonzero_fraction) {
        return Err("must be between 0 and 10000".into());
    }
    Ok(value.to_owned())
}

fn valid_suite(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.len() > 64
        || !value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
    {
        Err("must be 1-64 lowercase ASCII letters, digits, '_' or '-'".into())
    } else {
        Ok(value.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_match_the_gateway_format() {
        for price in ["0", ".5", "5.", "2.25", "10000", "10000.000"] {
            assert!(valid_price(price).is_ok(), "{price} should be accepted");
        }
        for price in [
            "",
            ".",
            "-1",
            "+1",
            "1e3",
            "NaN",
            "10000.1",
            "10000.0000000000000001",
            "1.2.3",
        ] {
            assert!(valid_price(price).is_err(), "{price} should be rejected");
        }
    }

    #[test]
    fn urls_must_be_public_style_https_base_urls() {
        assert!(valid_https_url("https://provider.example.com/v1").is_ok());
        assert!(valid_https_url("http://provider.example.com").is_err());
        assert!(valid_https_url("https://user@provider.example.com").is_err());
        assert!(valid_https_url("https://provider.example.com/?key=secret").is_err());
    }

    #[test]
    fn validates_suites() {
        assert!(valid_suite("tool_eval-2").is_ok());
        assert!(valid_suite("Protocol").is_err());
        assert!(valid_suite("tool eval").is_err());
    }

    #[test]
    fn deduplicates_capabilities() {
        let options = EndpointOptionsArgs {
            upstream_model_name: None,
            context_window: None,
            quantization: None,
            capability: vec![Capability::Tools, Capability::Vision, Capability::Tools],
        };
        assert_eq!(options.capability_names(), vec!["tools", "vision"]);
    }
}
