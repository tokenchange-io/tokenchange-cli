use std::time::Duration;

use self_update::{ReleaseAsset, VersionStatus};
use serde_json::{Value, json};

use crate::error::Error;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Check GitHub Releases and optionally replace the current executable.
///
/// # Errors
///
/// Returns release lookup, download, verification, or executable replacement errors.
pub fn run(check_only: bool, timeout_seconds: u64) -> Result<Value, Error> {
    let updater = self_update::backends::github::Update::configure()
        .repo_owner("tokenchange-io")
        .repo_name("tokenchange-cli")
        .bin_name("tokenchange")
        .current_version(CURRENT_VERSION)
        .asset_matcher(select_release_asset)
        .auth_token_from_env()
        .timeout(Duration::from_secs(timeout_seconds))
        .show_download_progress(false)
        .show_output(false)
        .no_confirm(true)
        .check_install_path_writable(true)
        .build()?;

    if check_only {
        if let Some(release) = updater.get_latest_release()?.into_vec().into_iter().next() {
            let latest_version = release.version();
            let status = if self_update::version::bump_is_greater(CURRENT_VERSION, latest_version)?
            {
                "update_available"
            } else {
                "up_to_date"
            };
            Ok(json!({
                "current_version": CURRENT_VERSION,
                "latest_version": latest_version,
                "status": status
            }))
        } else {
            Ok(json!({
                "current_version": CURRENT_VERSION,
                "latest_version": CURRENT_VERSION,
                "status": "up_to_date"
            }))
        }
    } else {
        Ok(update_result(&updater.update()?))
    }
}

fn select_release_asset(assets: &[ReleaseAsset]) -> Option<ReleaseAsset> {
    let expected_name = format!(
        "tokenchange-{}.{}",
        self_update::get_target(),
        if cfg!(windows) { "zip" } else { "tar.gz" }
    );
    assets
        .iter()
        .find(|asset| asset.name() == expected_name)
        .cloned()
}

fn update_result(status: &VersionStatus) -> Value {
    let state = if status.is_updated() {
        "updated"
    } else {
        "up_to_date"
    };
    json!({
        "current_version": CURRENT_VERSION,
        "latest_version": status.version(),
        "status": state
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_the_archive_instead_of_its_checksum() {
        let archive_name = format!(
            "tokenchange-{}.{}",
            self_update::get_target(),
            if cfg!(windows) { "zip" } else { "tar.gz" }
        );
        let assets = vec![
            ReleaseAsset::new(
                format!("{archive_name}.sha256"),
                "https://example.com/checksum",
            ),
            ReleaseAsset::new(archive_name.clone(), "https://example.com/archive"),
        ];
        assert_eq!(
            select_release_asset(&assets).map(|asset| asset.name().to_owned()),
            Some(archive_name)
        );
    }

    #[test]
    fn reports_updated_and_up_to_date_versions() {
        assert_eq!(
            update_result(&VersionStatus::Updated("0.3.0".into())),
            json!({
                "current_version": CURRENT_VERSION,
                "latest_version": "0.3.0",
                "status": "updated"
            })
        );
        assert_eq!(
            update_result(&VersionStatus::UpToDate(CURRENT_VERSION.into())),
            json!({
                "current_version": CURRENT_VERSION,
                "latest_version": CURRENT_VERSION,
                "status": "up_to_date"
            })
        );
    }
}
