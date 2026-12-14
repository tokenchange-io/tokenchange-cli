use std::fmt;

use keyring::Entry;
use serde::{Deserialize, Serialize};

use crate::client::validate_token;
use crate::config::{DEFAULT_BASE_URL, normalize_base_url};
use crate::error::Error;

const KEYCHAIN_SERVICE: &str = "io.tokenchange.cli";
const ACTIVE_BASE_URL_ACCOUNT: &str = "active-base-url";
const CONTEXT_INDEX_ACCOUNT: &str = "context-index";
const INFERENCE_KEY_ACCOUNT_PREFIX: &str = "inference-key:";

pub struct ResolvedCredentials {
    pub base_url: String,
    pub token: String,
}

impl fmt::Debug for ResolvedCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResolvedCredentials")
            .field("base_url", &self.base_url)
            .field("token", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct InferenceKey {
    pub id: String,
    pub secret: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inference_base_url: Option<String>,
}

impl fmt::Debug for InferenceKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InferenceKey")
            .field("id", &self.id)
            .field("secret", &"[REDACTED]")
            .field("user_id", &self.user_id)
            .field("inference_base_url", &self.inference_base_url)
            .finish()
    }
}

pub struct ContextStatus {
    pub base_url: String,
    pub authenticated: bool,
}

pub struct Context {
    pub base_url: String,
    pub active: bool,
}

trait CredentialStore {
    fn load(&self, account: &str) -> Result<Option<String>, Error>;
    fn save(&self, account: &str, value: &str) -> Result<(), Error>;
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

    fn save(&self, account: &str, value: &str) -> Result<(), Error> {
        Self::entry(account)?.set_password(value)?;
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

/// Resolve the selected base URL and token, preferring explicit overrides.
///
/// # Errors
///
/// Returns an error for an invalid base URL, an unavailable keychain, or missing credentials.
pub fn resolve(
    provided_token: Option<String>,
    base_url: Option<&str>,
) -> Result<ResolvedCredentials, Error> {
    resolve_with(provided_token, base_url, &KeychainStore)
}

/// Load the reusable inference key for a normalized management base URL.
///
/// # Errors
///
/// Returns an error for an invalid base URL or a keychain failure.
pub fn load_inference_key(base_url: &str) -> Result<Option<InferenceKey>, Error> {
    load_inference_key_with(base_url, &KeychainStore)
}

/// Save a reusable inference key ID and secret without changing the management credential.
///
/// # Errors
///
/// Returns an error for an invalid base URL, a blank key, or a keychain failure.
pub fn save_inference_key(base_url: &str, key: &InferenceKey) -> Result<(), Error> {
    save_inference_key_with(base_url, key, &KeychainStore)
}

/// Delete the stored launcher inference key for a management base URL.
///
/// # Errors
///
/// Returns an error for an invalid base URL or a keychain failure.
pub fn delete_inference_key(base_url: &str) -> Result<bool, Error> {
    delete_inference_key_with(base_url, &KeychainStore)
}

/// Return the explicitly selected URL or the active URL saved by the last successful login.
///
/// # Errors
///
/// Returns an error for an invalid stored or supplied base URL, or a keychain failure.
pub fn selected_base_url(base_url: Option<&str>) -> Result<String, Error> {
    selected_base_url_with(base_url, &KeychainStore)
}

/// Inspect the effective context without printing or validating a token.
///
/// # Errors
///
/// Returns an error for an invalid base URL or a keychain failure.
pub fn status(
    provided_token: Option<&str>,
    base_url: Option<&str>,
) -> Result<ContextStatus, Error> {
    status_with(provided_token, base_url, &KeychainStore)
}

/// Save a token and its base URL in the OS keychain.
///
/// The URL becomes the active environment for subsequent commands without an override. Returns
/// the normalized base URL.
///
/// # Errors
///
/// Returns an error for a blank token, an invalid base URL, or a keychain failure.
pub fn save(base_url: Option<&str>, token: &str) -> Result<String, Error> {
    save_with(base_url, token, &KeychainStore)
}

/// List saved base-URL contexts, marking the active one.
///
/// # Errors
///
/// Returns an error for a keychain failure.
pub fn contexts() -> Result<Vec<Context>, Error> {
    contexts_with(&KeychainStore)
}

/// Activate a previously saved login without changing its token.
///
/// # Errors
///
/// Returns an error for an invalid URL, a missing saved login, or a keychain failure.
pub fn switch(base_url: &str) -> Result<String, Error> {
    switch_with(base_url, &KeychainStore)
}

/// Delete management and launcher-inference tokens, clearing the active base URL when selected.
///
/// Returns the normalized base URL and whether a stored token was deleted.
///
/// # Errors
///
/// Returns an error for an invalid base URL or a keychain failure.
pub fn delete(base_url: Option<&str>) -> Result<(String, bool), Error> {
    delete_with(base_url, &KeychainStore)
}

fn account(base_url: &str) -> Result<String, Error> {
    normalize_base_url(base_url).map(|url| url.as_str().to_owned())
}

fn inference_account(base_url: &str) -> Result<String, Error> {
    Ok(format!(
        "{INFERENCE_KEY_ACCOUNT_PREFIX}{}",
        account(base_url)?
    ))
}

fn load_inference_key_with<S: CredentialStore>(
    base_url: &str,
    store: &S,
) -> Result<Option<InferenceKey>, Error> {
    store
        .load(&inference_account(base_url)?)?
        .filter(|value| !value.trim().is_empty())
        .map(|value| serde_json::from_str(&value).map_err(Error::from))
        .transpose()
}

fn save_inference_key_with<S: CredentialStore>(
    base_url: &str,
    key: &InferenceKey,
    store: &S,
) -> Result<(), Error> {
    if key.id.trim().is_empty() || key.secret.trim().is_empty() {
        return Err(Error::Config(
            "the inference key ID and secret cannot be empty".into(),
        ));
    }
    store.save(&inference_account(base_url)?, &serde_json::to_string(key)?)
}

fn delete_inference_key_with<S: CredentialStore>(base_url: &str, store: &S) -> Result<bool, Error> {
    store.delete(&inference_account(base_url)?)
}

fn load_index<S: CredentialStore>(store: &S) -> Result<Vec<String>, Error> {
    let Some(raw) = store.load(CONTEXT_INDEX_ACCOUNT)? else {
        return Ok(Vec::new());
    };
    Ok(raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

fn index_insert<S: CredentialStore>(store: &S, base_url: &str) -> Result<(), Error> {
    let mut index = load_index(store)?;
    if index.iter().any(|entry| entry == base_url) {
        return Ok(());
    }
    index.push(base_url.to_owned());
    index.sort();
    store.save(CONTEXT_INDEX_ACCOUNT, &index.join("\n"))
}

fn index_remove<S: CredentialStore>(store: &S, base_url: &str) -> Result<(), Error> {
    let mut index = load_index(store)?;
    let before = index.len();
    index.retain(|entry| entry != base_url);
    if index.len() == before {
        return Ok(());
    }
    if index.is_empty() {
        store.delete(CONTEXT_INDEX_ACCOUNT)?;
    } else {
        store.save(CONTEXT_INDEX_ACCOUNT, &index.join("\n"))?;
    }
    Ok(())
}

fn contexts_with<S: CredentialStore>(store: &S) -> Result<Vec<Context>, Error> {
    let active = store
        .load(ACTIVE_BASE_URL_ACCOUNT)?
        .and_then(|value| account(&value).ok());
    let mut base_urls = load_index(store)?;
    // Include the active context even if it predates the saved index.
    if let Some(active) = &active
        && !base_urls.iter().any(|entry| entry == active)
    {
        base_urls.push(active.clone());
        base_urls.sort();
    }
    // Filter out phantom entries whose keychain token was removed externally.
    let mut contexts = Vec::with_capacity(base_urls.len());
    for base_url in base_urls {
        if store.load(&base_url)?.is_some() {
            contexts.push(Context {
                active: active.as_deref() == Some(base_url.as_str()),
                base_url,
            });
        }
    }
    Ok(contexts)
}

fn selected_base_url_with<S: CredentialStore>(
    base_url: Option<&str>,
    store: &S,
) -> Result<String, Error> {
    if let Some(base_url) = base_url {
        return account(base_url);
    }

    match store.load(ACTIVE_BASE_URL_ACCOUNT)? {
        Some(base_url) => account(&base_url),
        None => account(DEFAULT_BASE_URL),
    }
}

fn status_with<S: CredentialStore>(
    provided_token: Option<&str>,
    base_url: Option<&str>,
    store: &S,
) -> Result<ContextStatus, Error> {
    let base_url = selected_base_url_with(base_url, store)?;
    let authenticated = match provided_token {
        Some(token) => !token.trim().is_empty(),
        None => store.load(&base_url)?.is_some(),
    };
    Ok(ContextStatus {
        base_url,
        authenticated,
    })
}

fn resolve_with<S: CredentialStore>(
    provided_token: Option<String>,
    base_url: Option<&str>,
    store: &S,
) -> Result<ResolvedCredentials, Error> {
    let base_url = selected_base_url_with(base_url, store)?;
    if let Some(token) = provided_token {
        return Ok(ResolvedCredentials { base_url, token });
    }

    let token = store.load(&base_url)?.ok_or_else(|| {
        Error::Config(format!(
            "an API token is required for {base_url}; run `tokenchange auth login`, set TOKENCHANGE_API_TOKEN, or pass --api-token"
        ))
    })?;
    Ok(ResolvedCredentials { base_url, token })
}

fn save_with<S: CredentialStore>(
    base_url: Option<&str>,
    token: &str,
    store: &S,
) -> Result<String, Error> {
    validate_token(token)?;

    let base_url = selected_base_url_with(base_url, store)?;
    let previous_token = store.load(&base_url)?;
    let previous_active = store.load(ACTIVE_BASE_URL_ACCOUNT)?;
    store.save(&base_url, token)?;
    if let Err(error) = store.save(ACTIVE_BASE_URL_ACCOUNT, &base_url) {
        restore_entry(store, &base_url, previous_token.as_deref());
        return Err(error);
    }
    if let Err(error) = index_insert(store, &base_url) {
        restore_entry(store, &base_url, previous_token.as_deref());
        restore_entry(store, ACTIVE_BASE_URL_ACCOUNT, previous_active.as_deref());
        return Err(error);
    }
    Ok(base_url)
}

fn restore_entry<S: CredentialStore>(store: &S, account: &str, previous: Option<&str>) {
    let _ = match previous {
        Some(value) => store.save(account, value),
        None => store.delete(account).map(|_| ()),
    };
}

fn switch_with<S: CredentialStore>(base_url: &str, store: &S) -> Result<String, Error> {
    let base_url = account(base_url)?;
    if store.load(&base_url)?.is_none() {
        return Err(Error::Config(format!(
            "no saved login exists for {base_url}; run `tokenchange --base-url {base_url} auth login` first"
        )));
    }

    store.save(ACTIVE_BASE_URL_ACCOUNT, &base_url)?;
    index_insert(store, &base_url)?;
    Ok(base_url)
}

fn delete_with<S: CredentialStore>(
    base_url: Option<&str>,
    store: &S,
) -> Result<(String, bool), Error> {
    let base_url = selected_base_url_with(base_url, store)?;
    store.delete(&inference_account(&base_url)?)?;
    let active_matches = store
        .load(ACTIVE_BASE_URL_ACCOUNT)?
        .and_then(|value| account(&value).ok())
        .as_deref()
        == Some(base_url.as_str());
    let deleted = store.delete(&base_url)?;
    if active_matches {
        store.delete(ACTIVE_BASE_URL_ACCOUNT)?;
    }
    index_remove(store, &base_url)?;
    Ok((base_url, deleted))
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

        fn save(&self, account: &str, value: &str) -> Result<(), Error> {
            self.values
                .borrow_mut()
                .insert(account.to_owned(), value.to_owned());
            Ok(())
        }

        fn delete(&self, account: &str) -> Result<bool, Error> {
            Ok(self.values.borrow_mut().remove(account).is_some())
        }
    }

    #[test]
    fn explicit_tokens_override_the_stored_token() {
        let store = MemoryStore::default();
        save_with(Some("https://api.tokenchange.io"), "tcg_stored", &store).expect("save");
        let resolved = resolve_with(
            Some("tcg_override".into()),
            Some("https://api.tokenchange.io"),
            &store,
        )
        .expect("token");
        assert_eq!(resolved.token, "tcg_override");
    }

    #[test]
    fn stored_tokens_are_scoped_to_the_normalized_base_url() {
        let store = MemoryStore::default();
        save_with(
            Some("https://testing.tokenchange.io/api"),
            "tcg_staging",
            &store,
        )
        .expect("save staging");
        save_with(Some("https://api.tokenchange.io"), "tcg_production", &store)
            .expect("save production");

        let staging = resolve_with(None, Some("https://testing.tokenchange.io/api/"), &store)
            .expect("staging token");
        assert_eq!(staging.token, "tcg_staging");
        let production = resolve_with(None, Some("https://api.tokenchange.io"), &store)
            .expect("production token");
        assert_eq!(production.token, "tcg_production");
    }

    #[test]
    fn login_saves_the_active_base_url_for_future_commands() {
        let store = MemoryStore::default();
        save_with(
            Some("https://testing.tokenchange.io"),
            "tcg_testing",
            &store,
        )
        .expect("save testing");

        let resolved = resolve_with(None, None, &store).expect("active credentials");
        assert_eq!(resolved.base_url, "https://testing.tokenchange.io/");
        assert_eq!(resolved.token, "tcg_testing");

        let production = resolve_with(None, Some("https://api.tokenchange.io"), &store)
            .expect_err("production token was not saved");
        assert!(production.to_string().contains("api.tokenchange.io"));
    }

    #[test]
    fn no_active_login_defaults_to_production() {
        let error = resolve_with(None, None, &MemoryStore::default()).expect_err("missing token");
        assert!(error.to_string().contains(DEFAULT_BASE_URL));
        assert!(error.to_string().contains("tokenchange auth login"));
    }

    #[test]
    fn status_reports_the_effective_context_and_credential_availability() {
        let store = MemoryStore::default();
        let initial = status_with(None, None, &store).expect("initial status");
        assert_eq!(initial.base_url, "https://api.tokenchange.io/");
        assert!(!initial.authenticated);

        save_with(
            Some("https://testing.tokenchange.io"),
            "tcg_testing",
            &store,
        )
        .expect("save testing");
        let active = status_with(None, None, &store).expect("active status");
        assert_eq!(active.base_url, "https://testing.tokenchange.io/");
        assert!(active.authenticated);

        let overridden = status_with(
            Some("tcg_override"),
            Some("https://api.tokenchange.io"),
            &store,
        )
        .expect("overridden status");
        assert_eq!(overridden.base_url, "https://api.tokenchange.io/");
        assert!(overridden.authenticated);
        assert!(
            !status_with(Some(" "), Some("https://api.tokenchange.io"), &store)
                .expect("blank token status")
                .authenticated
        );
    }

    #[test]
    fn switching_activates_an_existing_login() {
        let store = MemoryStore::default();
        save_with(
            Some("https://testing.tokenchange.io"),
            "tcg_testing",
            &store,
        )
        .expect("save testing");
        save_with(Some("https://api.tokenchange.io"), "tcg_production", &store)
            .expect("save production");

        assert_eq!(
            switch_with("https://testing.tokenchange.io", &store).expect("switch"),
            "https://testing.tokenchange.io/"
        );
        let resolved = resolve_with(None, None, &store).expect("active credentials");
        assert_eq!(resolved.base_url, "https://testing.tokenchange.io/");
        assert_eq!(resolved.token, "tcg_testing");
    }

    #[test]
    fn switching_rejects_an_unknown_login() {
        let error = switch_with("https://testing.tokenchange.io", &MemoryStore::default())
            .expect_err("unknown context must fail");
        assert!(error.to_string().contains("no saved login exists"));
    }

    #[test]
    fn contexts_list_saved_logins_and_mark_the_active_one() {
        let store = MemoryStore::default();
        save_with(Some("https://api.tokenchange.io"), "tcg_prod", &store).expect("save production");
        save_with(
            Some("https://testing.tokenchange.io"),
            "tcg_testing",
            &store,
        )
        .expect("save testing");

        let contexts = contexts_with(&store).expect("contexts");
        let listed: Vec<(&str, bool)> = contexts
            .iter()
            .map(|context| (context.base_url.as_str(), context.active))
            .collect();
        assert_eq!(
            listed,
            vec![
                ("https://api.tokenchange.io/", false),
                ("https://testing.tokenchange.io/", true),
            ]
        );
    }

    #[test]
    fn logout_removes_the_context_from_the_index() {
        let store = MemoryStore::default();
        save_with(Some("https://api.tokenchange.io"), "tcg_prod", &store).expect("save production");
        save_with(
            Some("https://testing.tokenchange.io"),
            "tcg_testing",
            &store,
        )
        .expect("save testing");

        delete_with(Some("https://testing.tokenchange.io"), &store).expect("delete testing");
        let remaining: Vec<String> = contexts_with(&store)
            .expect("contexts")
            .into_iter()
            .map(|context| context.base_url)
            .collect();
        assert_eq!(remaining, vec!["https://api.tokenchange.io/".to_owned()]);
    }

    #[test]
    fn logout_clears_the_matching_active_base_url() {
        let store = MemoryStore::default();
        save_with(Some("https://api.tokenchange.io"), "tcg_test", &store).expect("save");
        assert_eq!(
            delete_with(None, &store).expect("delete"),
            ("https://api.tokenchange.io/".into(), true)
        );
        assert_eq!(
            store
                .load(ACTIVE_BASE_URL_ACCOUNT)
                .expect("read active base URL"),
            None
        );
        assert_eq!(
            delete_with(None, &store).expect("delete"),
            ("https://api.tokenchange.io/".into(), false)
        );
    }

    #[test]
    fn inference_keys_are_reusable_scoped_and_removed_on_logout() {
        let store = MemoryStore::default();
        let base_url = "https://testing.tokenchange.io/";
        save_with(Some(base_url), "tcg_management", &store).expect("save management token");
        save_inference_key_with(
            base_url,
            &InferenceKey {
                id: "key-launcher".into(),
                secret: "ask_launcher".into(),
                user_id: Some("user-1".into()),
                inference_base_url: Some("https://inference.staging.tokenchange.io".into()),
            },
            &store,
        )
        .expect("save inference key");

        let stored = load_inference_key_with(base_url, &store)
            .expect("load inference key")
            .expect("stored inference key");
        assert_eq!(stored.id, "key-launcher");
        assert_eq!(stored.secret, "ask_launcher");
        assert_eq!(stored.user_id.as_deref(), Some("user-1"));
        assert!(!format!("{stored:?}").contains("ask_launcher"));
        assert_eq!(
            resolve_with(None, Some(base_url), &store)
                .expect("management token remains unchanged")
                .token,
            "tcg_management"
        );
        assert!(
            load_inference_key_with("https://api.tokenchange.io", &store)
                .expect("other context has no inference key")
                .is_none()
        );

        delete_with(Some(base_url), &store).expect("logout");
        assert!(
            load_inference_key_with(base_url, &store)
                .expect("load after logout")
                .is_none()
        );
    }

    #[test]
    fn contexts_skip_entries_whose_token_was_removed_externally() {
        let store = MemoryStore::default();
        save_with(Some("https://api.tokenchange.io"), "tcg_prod", &store).expect("save production");
        save_with(
            Some("https://testing.tokenchange.io"),
            "tcg_testing",
            &store,
        )
        .expect("save testing");
        store
            .delete("https://api.tokenchange.io/")
            .expect("simulate external deletion");

        let contexts = contexts_with(&store).expect("contexts");
        let listed: Vec<&str> = contexts
            .iter()
            .map(|context| context.base_url.as_str())
            .collect();
        assert_eq!(listed, vec!["https://testing.tokenchange.io/"]);
    }

    #[test]
    fn delete_clears_active_url_even_when_stored_without_trailing_slash() {
        let store = MemoryStore::default();
        store
            .save("https://api.tokenchange.io/", "tcg_prod")
            .expect("save token");
        store
            .save(ACTIVE_BASE_URL_ACCOUNT, "https://api.tokenchange.io")
            .expect("save non-normalized active URL");

        delete_with(Some("https://api.tokenchange.io"), &store).expect("delete");
        assert_eq!(
            store
                .load(ACTIVE_BASE_URL_ACCOUNT)
                .expect("read active base URL"),
            None
        );
    }
}
