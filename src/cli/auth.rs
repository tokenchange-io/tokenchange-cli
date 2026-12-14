use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Verify an API token's identity and save its base-URL context.
    Login,
    /// Show the effective base-URL context and whether credentials are available.
    Status,
    /// List saved base-URL contexts and show which one is active.
    Contexts,
    /// Switch to a previously saved login and make it active.
    Switch {
        /// Base URL of the saved login to activate.
        base_url: String,
    },
    /// Revoke the CLI-provisioned launcher key and remove local credentials.
    Logout {
        /// Remove local credentials even if remote launcher-key revocation fails.
        #[arg(long)]
        force: bool,
    },
}
