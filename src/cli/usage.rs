use clap::{Args, Subcommand, ValueEnum};

#[derive(Debug, Subcommand)]
pub enum UsageCommand {
    /// Aggregate usage over a time range. The default range is 7d.
    Summary(RangeArgs),
    /// Read zero-filled usage time-series buckets.
    Series(SeriesArgs),
}

#[derive(Debug, Args)]
pub struct RangeArgs {
    /// Usage time range.
    #[arg(long, value_enum)]
    pub range: Option<UsageRange>,
}

#[derive(Debug, Args)]
pub struct SeriesArgs {
    /// Usage time range.
    #[arg(long, value_enum)]
    pub range: Option<UsageRange>,

    /// Bucket size. Defaults to hour for 24h and day for longer ranges.
    #[arg(long, value_enum)]
    pub granularity: Option<Granularity>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum UsageRange {
    #[value(name = "24h")]
    TwentyFourHours,
    #[value(name = "7d")]
    SevenDays,
    #[value(name = "30d")]
    ThirtyDays,
}

impl UsageRange {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TwentyFourHours => "24h",
            Self::SevenDays => "7d",
            Self::ThirtyDays => "30d",
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Granularity {
    Hour,
    Day,
}

impl Granularity {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
        }
    }
}

impl RangeArgs {
    #[must_use]
    pub fn query(&self) -> Vec<(String, String)> {
        self.range
            .map(|range| vec![("range".into(), range.as_str().into())])
            .unwrap_or_default()
    }
}

impl SeriesArgs {
    #[must_use]
    pub fn query(&self) -> Vec<(String, String)> {
        let mut query = Vec::new();
        if let Some(range) = self.range {
            query.push(("range".into(), range.as_str().into()));
        }
        if let Some(granularity) = self.granularity {
            query.push(("granularity".into(), granularity.as_str().into()));
        }
        query
    }
}
