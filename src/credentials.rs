use keyring::Entry;

use crate::config::normalize_base_url;
use crate::error::Error;

const KEYCHAIN_SERVICE: &str = "io.tokenchange.cli";

trait CredentialStore {
    fn load(&self, account: &str) -> Result<Option<String>, Error>;
    fn save(&self, account: &str, token: &str) -> Result<(), Error>;
    fn delete(&self, account: &str) -> Result<bool, Error>;
}

struct KeychainStore;

impl KeychainStore {
    fn entry(account: &str) -> Result<Entry, Error> {
        Entry::new(KEYCHAIN_SERVICE, account).map_err(Error::from)
    }
}

impl CredentialStore for KeychainStore {
    fn load(&self, account: &str) -> Result<Option<String>, Error> {
        match Self::entry(account)?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn save(&self, account: &str, token: &str) -> Result<(), Error> {
        Self::entry(account)?.set_password(token)?;
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<bool, Error> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }
}

/// Resolve an explicitly supplied token before consulting the OS keychain.
///
/// # Errors
///
/// Returns an error for an invalid base URL, an unavailable keychain, or missing credentials.
pub fn resolve(provided: Option<String>, base_url: &str) -> Result<String, Error> {
    resolve_with(provided, base_url, &KeychainStore)
}

/// Save a token in the OS keychain and return its normalized base URL.
///
/// # Errors
///
/// Returns an error for a blank token, an invalid base URL, or a keychain failure.
pub fn save(base_url: &str, token: &str) -> Result<String, Error> {
    save_with(base_url, token, &KeychainStore)
}

/// Delete a token from the OS keychain.
///
/// Returns the normalized base URL and whether a stored credential was deleted.
///
/// # Errors
///
/// Returns an error for an invalid base URL or a keychain failure.
pub fn delete(base_url: &str) -> Result<(String, bool), Error> {
    delete_with(base_url, &KeychainStore)
}

fn account(base_url: &str) -> Result<String, Error> {
    normalize_base_url(base_url).map(|url| url.as_str().to_owned())
}

fn resolve_with<S: CredentialStore>(
    provided: Option<String>,
    base_url: &str,
    store: &S,
) -> Result<String, Error> {
    if let Some(token) = provided {
        return Ok(token);
    }

    store.load(&account(base_url)?)?.ok_or_else(|| {
        Error::Config(
            "an API token is required; run `tokenchange auth login`, set TOKENCHANGE_API_TOKEN, or pass --api-token".into(),
        )
    })
}

fn save_with<S: CredentialStore>(base_url: &str, token: &str, store: &S) -> Result<String, Error> {
    if token.trim().is_empty() {
        return Err(Error::Config("the API token cannot be empty".into()));
    }

    let account = account(base_url)?;
    store.save(&account, token)?;
    Ok(account)
}

fn delete_with<S: CredentialStore>(base_url: &str, store: &S) -> Result<(String, bool), Error> {
    let account = account(base_url)?;
    let deleted = store.delete(&account)?;
    Ok((account, deleted))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;

    #[derive(Default)]
    struct MemoryStore {
        values: RefCell<HashMap<String, String>>,
    }

    impl CredentialStore for MemoryStore {
        fn load(&self, account: &str) -> Result<Option<String>, Error> {
            Ok(self.values.borrow().get(account).cloned())
        }

        fn save(&self, account: &str, token: &str) -> Result<(), Error> {
            self.values
                .borrow_mut()
                .insert(account.to_owned(), token.to_owned());
            Ok(())
        }

        fn delete(&self, account: &str) -> Result<bool, Error> {
            Ok(self.values.borrow_mut().remove(account).is_some())
        }
    }

    #[test]
    fn explicit_tokens_override_the_stored_token() {
        let store = MemoryStore::default();
        save_with("https://api.tokenchange.io", "tcg_stored", &store).expect("save");
        assert_eq!(
            resolve_with(
                Some("tcg_override".into()),
                "https://api.tokenchange.io",
                &store
            )
            .expect("token"),
            "tcg_override"
        );
    }

    #[test]
    fn stored_tokens_are_scoped_to_the_normalized_base_url() {
        let store = MemoryStore::default();
        save_with("https://testing.tokenchange.io/api", "tcg_staging", &store)
            .expect("save staging");
        save_with("https://api.tokenchange.io", "tcg_production", &store).expect("save production");

        assert_eq!(
            resolve_with(None, "https://testing.tokenchange.io/api/", &store).expect("token"),
            "tcg_staging"
        );
        assert_eq!(
            resolve_with(None, "https://api.tokenchange.io", &store).expect("token"),
            "tcg_production"
        );
    }

    #[test]
    fn missing_credentials_include_login_guidance() {
        let error = resolve_with(None, "https://api.tokenchange.io", &MemoryStore::default())
            .expect_err("missing token");
        assert!(error.to_string().contains("tokenchange auth login"));
    }

    #[test]
    fn logout_reports_whether_an_entry_existed() {
        let store = MemoryStore::default();
        save_with("https://api.tokenchange.io", "tcg_test", &store).expect("save");
        assert_eq!(
            delete_with("https://api.tokenchange.io", &store).expect("delete"),
            ("https://api.tokenchange.io/".into(), true)
        );
        assert_eq!(
            delete_with("https://api.tokenchange.io", &store).expect("delete"),
            ("https://api.tokenchange.io/".into(), false)
        );
    }
}
