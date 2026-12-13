use clap::{Args, Subcommand, ValueEnum};

use super::Page;

#[derive(Debug, Subcommand)]
pub enum BillingCommand {
    /// Get the current credit balance in microcredits.
    Balance,
    /// List billing transactions, newest first.
    Transactions(TransactionsArgs),
}

#[derive(Debug, Args)]
pub struct TransactionsArgs {
    #[command(flatten)]
    pub page: Page,

    /// Filter by transaction kind.
    #[arg(long, value_enum)]
    pub kind: Option<TransactionKind>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum TransactionKind {
    Buy,
    Spend,
    Earn,
    Adjust,
    Promo,
}

impl TransactionKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Spend => "spend",
            Self::Earn => "earn",
            Self::Adjust => "adjust",
            Self::Promo => "promo",
        }
    }
}

impl TransactionsArgs {
    #[must_use]
    pub fn query(&self) -> Vec<(String, String)> {
        let mut query = self.page.query();
        if let Some(kind) = self.kind {
            query.push(("kind".into(), kind.as_str().into()));
        }
        query
    }
}
