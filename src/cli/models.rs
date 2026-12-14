use clap::{Args, Subcommand, ValueEnum};

use super::{Capability, Page, valid_non_empty, valid_resource_id};

#[derive(Debug, Subcommand)]
pub enum ModelsCommand {
    /// List active models in the public catalog.
    List(ListModelsArgs),
    /// Get a model by ID.
    Get(ResourceArgs),
    /// Browse public inference endpoints.
    Endpoints {
        #[command(subcommand)]
        command: ModelEndpointsCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum ModelEndpointsCommand {
    /// List public endpoints for a model.
    List(ModelEndpointsArgs),
    /// Get a public endpoint, including its latest validation results.
    Get(ResourceArgs),
}

#[derive(Debug, Args)]
pub struct ListModelsArgs {
    /// Filter by a model or endpoint capability, such as tools or vision.
    #[arg(long, value_enum)]
    pub capability: Option<Capability>,
}

#[derive(Debug, Args)]
pub struct ResourceArgs {
    /// Resource UUID.
    #[arg(value_name = "ID", value_parser = valid_resource_id)]
    pub id: String,
}

#[allow(clippy::doc_markdown)]
#[derive(Debug, Args)]
pub struct ModelEndpointsArgs {
    /// Model UUID.
    #[arg(value_name = "MODEL_ID", value_parser = valid_resource_id)]
    pub model_id: String,

    #[command(flatten)]
    pub page: Page,

    /// Endpoint sort field. Price defaults to ascending; other fields to descending.
    #[arg(long, value_enum)]
    pub sort: Option<EndpointSort>,

    /// Sort direction.
    #[arg(long, value_enum)]
    pub order: Option<SortOrder>,

    /// Filter by endpoint capability, such as tools or structured_output.
    #[arg(long, value_enum)]
    pub capability: Option<Capability>,

    /// Filter by an exact quantization label.
    #[arg(long, value_parser = valid_non_empty)]
    pub quantization: Option<String>,

    /// Require output throughput greater than this tokens-per-second value.
    #[arg(long, value_parser = positive_finite_f64)]
    pub min_output_tokens_per_sec: Option<f64>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "snake_case")]
pub enum EndpointSort {
    CreatedAt,
    Throughput,
    Price,
}

impl EndpointSort {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CreatedAt => "created_at",
            Self::Throughput => "throughput",
            Self::Price => "price",
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SortOrder {
    Asc,
    Desc,
}

impl SortOrder {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }
}

fn positive_finite_f64(value: &str) -> Result<f64, String> {
    let value = value
        .parse::<f64>()
        .map_err(|error| format!("must be a number: {error}"))?;
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err("must be a finite number greater than zero".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throughput_filter_must_be_positive_and_finite() {
        assert_eq!(positive_finite_f64("2.5"), Ok(2.5));
        assert!(positive_finite_f64("0").is_err());
        assert!(positive_finite_f64("-1").is_err());
        assert!(positive_finite_f64("NaN").is_err());
        assert!(positive_finite_f64("inf").is_err());
    }
}
