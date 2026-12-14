use clap::{Args, Subcommand, ValueEnum};
use serde::Serialize;

use super::{ConfirmArgs, IdempotencyArgs, Page, valid_resource_id};

#[derive(Debug, Subcommand)]
pub enum KeysCommand {
    /// List active and expired inference keys. Revoked keys are omitted.
    List(Page),
    /// Get an inference key by ID. The secret is never returned.
    Get(KeyArgs),
    /// Create an inference key and show its secret once.
    Create(CreateKeyArgs),
    /// Rotate an inference key and show its new secret once.
    Rotate(KeyConfirmMutationArgs),
    /// Permanently revoke an inference key.
    Revoke(KeyConfirmMutationArgs),
}

#[derive(Debug, Args)]
pub struct KeyArgs {
    /// Inference-key UUID.
    #[arg(value_name = "KEY_ID", value_parser = valid_resource_id)]
    pub key_id: String,
}

#[derive(Debug, Args)]
pub struct KeyConfirmMutationArgs {
    #[command(flatten)]
    pub key: KeyArgs,

    #[command(flatten)]
    pub idempotency: IdempotencyArgs,

    #[command(flatten)]
    pub confirm: ConfirmArgs,
}

#[derive(Debug, Args)]
pub struct CreateKeyArgs {
    /// Human-readable key name, up to 128 bytes.
    #[arg(long, value_parser = valid_name)]
    pub name: String,

    /// Allow all endpoints or only the supplied endpoint IDs. Inferred when omitted.
    #[arg(long, value_enum)]
    pub scope: Option<KeyScope>,

    /// Restrict the key to an endpoint. Repeat or use comma-separated values.
    #[arg(
        long,
        value_name = "ENDPOINT_ID",
        value_delimiter = ',',
        num_args = 1,
        value_parser = valid_endpoint_id
    )]
    pub endpoint_id: Vec<String>,

    /// Expiry as an RFC3339 timestamp. Omit for no expiry.
    #[arg(long, value_name = "RFC3339", value_parser = valid_rfc3339)]
    pub expires_at: Option<String>,

    #[command(flatten)]
    pub idempotency: IdempotencyArgs,
}

#[derive(Debug, Clone, Copy, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum KeyScope {
    All,
    Endpoints,
}

impl CreateKeyArgs {
    #[must_use]
    pub fn body(&self) -> CreateKeyBody<'_> {
        CreateKeyBody {
            name: &self.name,
            scope: self.scope,
            endpoint_ids: &self.endpoint_id,
            expires_at: self.expires_at.as_deref(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct CreateKeyBody<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<KeyScope>,
    endpoint_ids: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<&'a str>,
}

fn valid_endpoint_id(value: &str) -> Result<String, String> {
    valid_resource_id(value.trim())
}

fn valid_name(value: &str) -> Result<String, String> {
    if value.trim().is_empty() {
        Err("cannot be empty".into())
    } else if value.len() > 128 {
        Err("cannot exceed 128 bytes".into())
    } else {
        Ok(value.to_owned())
    }
}

fn valid_rfc3339(value: &str) -> Result<String, String> {
    let bytes = value.as_bytes();
    // Minimum RFC3339 length: YYYY-MM-DDTHH:MM:SSZ (20 bytes)
    if bytes.len() < 20 {
        return Err("must be an RFC3339 timestamp such as 2027-01-01T00:00:00Z".into());
    }
    let year = parse_digits(&bytes[0..4])?;
    let month = parse_digits(&bytes[5..7])?;
    let day = parse_digits(&bytes[8..10])?;
    let hour = parse_digits(&bytes[11..13])?;
    let minute = parse_digits(&bytes[14..16])?;
    let second = parse_digits(&bytes[17..19])?;

    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't' | b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return Err("must be an RFC3339 timestamp such as 2027-01-01T00:00:00Z".into());
    }
    if !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return Err("contains an out-of-range date or time component".into());
    }

    let mut pos = 19;
    if bytes.get(pos) == Some(&b'.') {
        pos += 1;
        let frac_start = pos;
        while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
            pos += 1;
        }
        if pos == frac_start {
            return Err("fractional seconds must include at least one digit".into());
        }
    }

    let tz = &bytes[pos..];
    let valid_tz = match tz {
        [b'Z' | b'z'] => true,
        [b'+' | b'-', h1, h2, b':', m1, m2] => {
            matches!(
                (parse_digits(&[*h1, *h2]), parse_digits(&[*m1, *m2])),
                (Ok(h), Ok(m)) if h <= 23 && m <= 59
            )
        }
        _ => false,
    };
    if !valid_tz {
        return Err("must end with 'Z' or a timezone offset like '+00:00'".into());
    }

    Ok(value.to_owned())
}

fn parse_digits(slice: &[u8]) -> Result<u32, String> {
    if !slice.iter().all(u8::is_ascii_digit) {
        return Err("must be an RFC3339 timestamp such as 2027-01-01T00:00:00Z".into());
    }
    let mut acc = 0_u32;
    for &byte in slice {
        acc = acc * 10 + u32::from(byte - b'0');
    }
    Ok(acc)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap =
                (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
            if leap { 29 } else { 28 }
        }
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_body_omits_dynamic_scope_and_expiry() {
        let args = CreateKeyArgs {
            name: "deploy".into(),
            scope: None,
            endpoint_id: vec!["endpoint-1".into()],
            expires_at: None,
            idempotency: IdempotencyArgs::default(),
        };
        assert_eq!(
            serde_json::to_value(args.body()).expect("body should serialize"),
            serde_json::json!({"name": "deploy", "endpoint_ids": ["endpoint-1"]})
        );
    }

    #[test]
    fn validates_names() {
        assert!(valid_name("deploy pipeline").is_ok());
        assert!(valid_name("  ").is_err());
        assert!(valid_name(&"a".repeat(129)).is_err());
    }

    #[test]
    fn trims_comma_separated_endpoint_ids() {
        assert_eq!(
            valid_endpoint_id(" endpoint-2 ").as_deref(),
            Ok("endpoint-2")
        );
        assert!(valid_endpoint_id("..").is_err());
        assert!(valid_endpoint_id("   ").is_err());
    }

    #[test]
    fn validates_rfc3339_timestamps() {
        for valid in [
            "2027-01-01T00:00:00Z",
            "2028-02-29T23:59:59.123456+05:30",
            "2027-06-15t12:30:00-07:00",
        ] {
            assert!(valid_rfc3339(valid).is_ok(), "{valid} should be accepted");
        }
        for invalid in [
            "",
            "tomorrow",
            "2027-02-29T00:00:00Z",
            "2027-13-01T00:00:00Z",
            "2027-01-01T24:00:00Z",
            "2027-01-01T00:00:00",
            "2027-01-01T00:00:00.Z",
            "2027-01-01T00:00:00+25:00",
        ] {
            assert!(
                valid_rfc3339(invalid).is_err(),
                "{invalid} should be rejected"
            );
        }
    }
}
