use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Store an API token in the OS keychain for the selected base URL.
    Login,
    /// Remove the API token stored for the selected base URL.
    Logout,
}
