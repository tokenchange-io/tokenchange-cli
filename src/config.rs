use std::net::IpAddr;

use url::{Host, Url};

use crate::error::Error;

pub const DEFAULT_BASE_URL: &str = "https://api.tokenchange.io";

pub fn normalize_base_url(value: &str) -> Result<Url, Error> {
    let mut base_url =
        Url::parse(value).map_err(|error| Error::Config(format!("invalid base URL: {error}")))?;
    if !matches!(base_url.scheme(), "http" | "https") {
        return Err(Error::Config("the base URL must use http or https".into()));
    }
    if base_url.scheme() == "http" && !is_loopback_host(&base_url) {
        return Err(Error::Config(
            "insecure http:// base URLs are only allowed for loopback hosts (localhost, 127.0.0.1, ::1); use https://".into(),
        ));
    }
    if base_url.query().is_some() || base_url.fragment().is_some() {
        return Err(Error::Config(
            "the base URL cannot contain a query or fragment".into(),
        ));
    }
    if !base_url.username().is_empty() || base_url.password().is_some() {
        return Err(Error::Config(
            "the base URL cannot contain user information".into(),
        ));
    }

    let base_path = format!("{}/", base_url.path().trim_end_matches('/'));
    base_url.set_path(&base_path);
    Ok(base_url)
}

fn is_loopback_host(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(domain)) => {
            let domain = domain.trim_end_matches('.');
            domain.eq_ignore_ascii_case("localhost")
                || domain
                    .rsplit_once('.')
                    .is_some_and(|(_, suffix)| suffix.eq_ignore_ascii_case("localhost"))
        }
        Some(Host::Ipv4(address)) => IpAddr::V4(address).is_loopback(),
        Some(Host::Ipv6(address)) => IpAddr::V6(address).is_loopback(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_equivalent_base_urls() {
        let url = normalize_base_url("https://testing.tokenchange.io/api/").expect("valid URL");
        assert_eq!(url.as_str(), "https://testing.tokenchange.io/api/");
        assert_eq!(
            normalize_base_url("https://testing.tokenchange.io/api")
                .expect("valid URL")
                .as_str(),
            url.as_str()
        );
    }

    #[test]
    fn allows_http_only_for_loopback_hosts() {
        for url in [
            "http://localhost:8080",
            "http://api.localhost:8080/v1",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
        ] {
            assert!(normalize_base_url(url).is_ok(), "{url} should be allowed");
        }
        let error = normalize_base_url("http://api.tokenchange.io")
            .expect_err("remote http URL should be rejected");
        assert!(error.to_string().contains("loopback"));
    }

    #[test]
    fn rejects_urls_with_credentials() {
        let error = normalize_base_url("https://user:secret@example.com")
            .expect_err("credentials should be rejected");
        assert!(error.to_string().contains("user information"));
    }
}
