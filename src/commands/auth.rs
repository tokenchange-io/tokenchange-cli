use serde_json::{Value, json};

use crate::cli::AuthCommand;
use crate::credentials;
use crate::error::Error;

pub fn run(
    command: &AuthCommand,
    base_url: &str,
    provided_token: Option<&str>,
) -> Result<Value, Error> {
    match command {
        AuthCommand::Login => login(base_url, provided_token),
        AuthCommand::Logout => logout(base_url, provided_token.is_some()),
    }
}

fn login(base_url: &str, provided_token: Option<&str>) -> Result<Value, Error> {
    let token = match provided_token {
        Some(token) => token.to_owned(),
        None => rpassword::prompt_password("TokenChange API token: ")
            .map_err(|error| Error::Config(format!("could not read the API token: {error}")))?,
    };
    let base_url = credentials::save(base_url, &token)?;
    Ok(json!({
        "base_url": base_url,
        "credential_store": "os_keychain",
        "logged_in": true
    }))
}

fn logout(base_url: &str, environment_override: bool) -> Result<Value, Error> {
    let (base_url, deleted) = credentials::delete(base_url)?;
    Ok(json!({
        "base_url": base_url,
        "deleted": deleted,
        "environment_override": environment_override
    }))
}
