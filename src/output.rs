use std::io::{self, Write};

use comfy_table::{ContentArrangement, Table, presets::UTF8_FULL};
use serde::Serialize;
use serde_json::Value;

use crate::error::Error;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputView {
    #[default]
    Auto,
    Models,
    Endpoints,
    ProviderEndpoints,
    Keys,
    Transactions,
    UsageSeries,
    Validations,
    Earnings,
    Contexts,
    EndpointDetail,
}

struct Column {
    field: &'static str,
    label: &'static str,
}

const MODEL_COLUMNS: &[Column] = &[
    Column {
        field: "id",
        label: "Model ID",
    },
    Column {
        field: "slug",
        label: "Slug",
    },
    Column {
        field: "parameters",
        label: "Size",
    },
    Column {
        field: "capabilities",
        label: "Capabilities",
    },
    Column {
        field: "has_free_endpoints",
        label: "Free Endpoints",
    },
    Column {
        field: "has_uncensored_endpoints",
        label: "Uncensored Endpoints",
    },
];
const ENDPOINT_COLUMNS: &[Column] = &[
    Column {
        field: "id",
        label: "Endpoint ID",
    },
    Column {
        field: "model_id",
        label: "Model ID",
    },
    Column {
        field: "quantization",
        label: "Quantization",
    },
    Column {
        field: "output_tokens_per_sec",
        label: "Output Tok/s",
    },
    Column {
        field: "input_per_million",
        label: "Input $/M",
    },
    Column {
        field: "output_per_million",
        label: "Output $/M",
    },
    Column {
        field: "availability",
        label: "Availability",
    },
];
const KEY_COLUMNS: &[Column] = &[
    Column {
        field: "id",
        label: "Key ID",
    },
    Column {
        field: "name",
        label: "Name",
    },
    Column {
        field: "scope",
        label: "Scope",
    },
    Column {
        field: "prefix",
        label: "Prefix",
    },
    Column {
        field: "expires_at",
        label: "Expires",
    },
];
const TRANSACTION_COLUMNS: &[Column] = &[
    Column {
        field: "id",
        label: "Transaction ID",
    },
    Column {
        field: "kind",
        label: "Kind",
    },
    Column {
        field: "model_id",
        label: "Model",
    },
    Column {
        field: "endpoint_id",
        label: "Endpoint",
    },
    Column {
        field: "amount_micro",
        label: "Amount",
    },
    Column {
        field: "balance_after_micro",
        label: "Balance",
    },
    Column {
        field: "created_at",
        label: "Created",
    },
];
const USAGE_COLUMNS: &[Column] = &[
    Column {
        field: "ts",
        label: "Time",
    },
    Column {
        field: "requests",
        label: "Requests",
    },
    Column {
        field: "tokens_in",
        label: "Input Tokens",
    },
    Column {
        field: "tokens_out",
        label: "Output Tokens",
    },
    Column {
        field: "tokens_cached",
        label: "Cached Tokens",
    },
];
const PROVIDER_ENDPOINT_COLUMNS: &[Column] = &[
    Column {
        field: "id",
        label: "Endpoint ID",
    },
    Column {
        field: "model_id",
        label: "Model ID",
    },
    Column {
        field: "quantization",
        label: "Quantization",
    },
    Column {
        field: "slots",
        label: "Slots",
    },
    Column {
        field: "availability",
        label: "Availability",
    },
    Column {
        field: "url",
        label: "Upstream URL",
    },
];
const VALIDATION_COLUMNS: &[Column] = &[
    Column {
        field: "id",
        label: "Validation ID",
    },
    Column {
        field: "suite",
        label: "Suite",
    },
    Column {
        field: "kind",
        label: "Kind",
    },
    Column {
        field: "status",
        label: "Status",
    },
    Column {
        field: "finished_at",
        label: "Finished",
    },
];
const SCHEDULE_COLUMNS: &[Column] = &[
    Column {
        field: "suite",
        label: "Suite",
    },
    Column {
        field: "kind",
        label: "Kind",
    },
    Column {
        field: "last_finished_at",
        label: "Last Finished",
    },
    Column {
        field: "next_due_at",
        label: "Next Due",
    },
];
const EARNINGS_COLUMNS: &[Column] = &[
    Column {
        field: "endpoint_slug",
        label: "Endpoint",
    },
    Column {
        field: "requests",
        label: "Requests",
    },
    Column {
        field: "charged_micro",
        label: "Charged",
    },
    Column {
        field: "earned_micro",
        label: "Earned",
    },
];
const CONTEXT_COLUMNS: &[Column] = &[
    Column {
        field: "base_url",
        label: "Base URL",
    },
    Column {
        field: "active",
        label: "Active",
    },
];
const FALLBACK_COLUMNS: &[Column] = &[
    Column {
        field: "id",
        label: "ID",
    },
    Column {
        field: "name",
        label: "Name",
    },
    Column {
        field: "status",
        label: "Status",
    },
];

/// Write a JSON response to standard output.
///
/// # Errors
///
/// Returns an error when JSON serialization or writing to standard output fails.
pub fn print_json<T: Serialize>(value: &T, compact: bool) -> Result<(), Error> {
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let written = if compact {
        serde_json::to_writer(&mut output, value)
    } else {
        serde_json::to_writer_pretty(&mut output, value)
    };
    match written {
        Ok(()) => {}
        Err(error) if error.io_error_kind() == Some(io::ErrorKind::BrokenPipe) => return Ok(()),
        Err(error) => return Err(error.into()),
    }
    match output.write_all(b"\n").and_then(|()| output.flush()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Write a concise, resource-aware representation of a response to standard output.
///
/// # Errors
///
/// Returns an error when response conversion or writing to standard output fails.
pub fn print_human<T: Serialize>(value: &T) -> Result<(), Error> {
    print_human_with_view(value, OutputView::Auto)
}

/// Write a human-readable representation using an explicit resource view.
///
/// # Errors
///
/// Returns an error when response conversion or writing to standard output fails.
pub fn print_human_with_view<T: Serialize>(value: &T, view: OutputView) -> Result<(), Error> {
    let value = serde_json::to_value(value)?;
    let output = human_output_with_view(&value, view);
    if !output.is_empty() {
        let stdout = io::stdout();
        let mut writer = stdout.lock();
        match writer
            .write_all(output.as_bytes())
            .and_then(|()| writer.write_all(b"\n"))
            .and_then(|()| writer.flush())
        {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

#[cfg(test)]
fn human_output(value: &Value) -> String {
    human_output_with_view(value, OutputView::Auto)
}

fn human_output_with_view(value: &Value, view: OutputView) -> String {
    let mut sections = Vec::new();
    render_value(value, None, view, &mut sections);
    sections.join("\n\n")
}

fn render_value(
    value: &Value,
    heading: Option<&str>,
    view: OutputView,
    sections: &mut Vec<String>,
) {
    match value {
        Value::Object(object) if object.contains_key("key") && object.contains_key("secret") => {
            sections.push(format!("Secret: {}", inline(&object["secret"])));
            render_object(&object["key"], Some("Key"), view, sections);
        }
        Value::Object(_) => render_object(value, heading, view, sections),
        Value::Array(values) if is_object_list(value) => {
            push_section(sections, heading, &records(values, view));
        }
        _ => push_section(sections, heading, &inline(value)),
    }
}

fn render_object(
    value: &Value,
    heading: Option<&str>,
    view: OutputView,
    sections: &mut Vec<String>,
) {
    let Some(object) = value.as_object() else {
        push_section(sections, heading, &inline(value));
        return;
    };

    if let Some(heading) = heading {
        sections.push(heading.to_owned());
    }

    let fields: Vec<String> = object
        .iter()
        .filter(|(name, _)| include_detail_field(name, view))
        .filter(|(_, value)| !matches!(value, Value::Object(_) | Value::Array(_)))
        .map(|(name, value)| {
            let (label, rendered) = detail_field(name, value);
            format!("{label}: {rendered}")
        })
        .collect();
    if !fields.is_empty() {
        sections.push(fields.join("\n"));
    }

    let simple_arrays: Vec<String> = object
        .iter()
        .filter(|(name, _)| include_detail_field(name, view))
        .filter(|(_, value)| {
            matches!(value, Value::Array(items) if items.iter().all(|item| !item.is_object()))
        })
        .map(|(name, value)| format!("{}: {}", label(name), inline(value)))
        .collect();
    if !simple_arrays.is_empty() {
        sections.push(simple_arrays.join("\n"));
    }

    for (name, value) in object {
        match name.as_str() {
            "data" => {
                if value.as_array().is_some_and(Vec::is_empty) {
                    sections.push("No results.".into());
                } else if let Some(values) = value.as_array() {
                    push_section(sections, None, &records(values, view));
                }
            }
            "next_cursor" => {
                if let Some(cursor) = value.as_str() {
                    sections.push(format!("Next cursor: {cursor}"));
                }
            }
            _ => match value {
                Value::Object(_) if include_detail_field(name, view) => {
                    render_object(value, Some(&label(name)), view, sections);
                }
                Value::Array(_) if include_detail_field(name, view) && is_object_list(value) => {
                    if let Some(values) = value.as_array() {
                        push_section(
                            sections,
                            Some(&label(name)),
                            &records(values, OutputView::Auto),
                        );
                    }
                }
                _ => {}
            },
        }
    }
}

fn records(values: &[Value], view: OutputView) -> String {
    if values.is_empty() {
        return "No results.".into();
    }
    let columns = columns_for_view(view)
        .or_else(|| values.first().map(columns_for))
        .unwrap_or(FALLBACK_COLUMNS);
    let mut table = Table::new();
    table
        .load_style(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Disabled)
        .set_header(columns.iter().map(|column| column.label));

    for value in values {
        if let Some(object) = value.as_object() {
            table.add_row(columns.iter().map(|column| {
                lookup_column(object, column.field)
                    .map_or_else(|| "-".into(), |value| cell(column.field, value))
            }));
        }
    }
    table.to_string()
}

fn lookup_column<'a>(object: &'a serde_json::Map<String, Value>, field: &str) -> Option<&'a Value> {
    object.get(field).or_else(|| match field {
        "prefix" => object.get("key_prefix"),
        "input_per_million" | "output_per_million" => object
            .get("pricing")
            .and_then(Value::as_object)
            .and_then(|pricing| pricing.get(field)),
        _ => None,
    })
}

fn columns_for_view(view: OutputView) -> Option<&'static [Column]> {
    match view {
        OutputView::Models => Some(MODEL_COLUMNS),
        OutputView::Endpoints => Some(ENDPOINT_COLUMNS),
        OutputView::ProviderEndpoints => Some(PROVIDER_ENDPOINT_COLUMNS),
        OutputView::Keys => Some(KEY_COLUMNS),
        OutputView::Transactions => Some(TRANSACTION_COLUMNS),
        OutputView::UsageSeries => Some(USAGE_COLUMNS),
        OutputView::Validations => Some(VALIDATION_COLUMNS),
        OutputView::Earnings => Some(EARNINGS_COLUMNS),
        OutputView::Contexts => Some(CONTEXT_COLUMNS),
        OutputView::Auto | OutputView::EndpointDetail => None,
    }
}

fn cell(field: &str, value: &Value) -> String {
    if is_micro_field(field)
        && let Some(micro) = value.as_i64()
    {
        return format_credits(micro);
    }
    inline(value)
}

fn detail_field(name: &str, value: &Value) -> (String, String) {
    if is_micro_field(name)
        && let Some(micro) = value.as_i64()
    {
        return (credit_label(name), format_credits(micro));
    }
    (label(name), inline(value))
}

fn is_micro_field(name: &str) -> bool {
    matches!(
        name,
        "balance_micro"
            | "amount_micro"
            | "balance_after_micro"
            | "charged_micro"
            | "earned_micro"
            | "total_charged_micro"
            | "total_earned_micro"
            | "cost_micro"
            | "spend_micro"
            | "credit_micro"
            | "credits_micro"
    )
}

/// Rename a microcredit field so the human label reflects whole credits.
fn credit_label(name: &str) -> String {
    label(name.strip_suffix("_micro").unwrap_or(name))
}

/// Render an integer count of microcredits as grouped whole credits.
///
/// One credit is one million microcredits. The exact integer stays available through `--json`.
fn format_credits(micro: i64) -> String {
    let negative = micro < 0;
    let magnitude = micro.unsigned_abs();
    let whole = magnitude / 1_000_000;
    let fraction = magnitude % 1_000_000;

    let mut grouped = String::new();
    let digits = whole.to_string();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }

    let mut rendered = String::new();
    if negative {
        rendered.push('-');
    }
    rendered.push_str(&grouped);
    if fraction != 0 {
        let fractional = format!("{fraction:06}");
        rendered.push('.');
        rendered.push_str(fractional.trim_end_matches('0'));
    }
    rendered
}

fn columns_for(value: &Value) -> &'static [Column] {
    let Some(object) = value.as_object() else {
        return FALLBACK_COLUMNS;
    };
    let has = |field: &str| object.contains_key(field);
    if has("base_url") && has("active") {
        CONTEXT_COLUMNS
    } else if has("endpoint_slug") {
        EARNINGS_COLUMNS
    } else if has("key_prefix") || (has("prefix") && has("scope")) {
        KEY_COLUMNS
    } else if has("balance_after_micro") {
        TRANSACTION_COLUMNS
    } else if has("next_due_at") {
        SCHEDULE_COLUMNS
    } else if has("suite") {
        VALIDATION_COLUMNS
    } else if has("ts") {
        USAGE_COLUMNS
    } else if has("model_id") && has("url") {
        PROVIDER_ENDPOINT_COLUMNS
    } else if has("model_id") {
        ENDPOINT_COLUMNS
    } else if has("slug") && has("capabilities") {
        MODEL_COLUMNS
    } else {
        FALLBACK_COLUMNS
    }
}

fn include_detail_field(name: &str, view: OutputView) -> bool {
    if matches!(name, "data" | "next_cursor" | "description" | "weights_url") {
        return false;
    }
    if view == OutputView::EndpointDetail {
        return !matches!(name, "created_at" | "updated_at");
    }
    !matches!(
        name,
        "metrics"
            | "created_at"
            | "updated_at"
            | "validated_at"
            | "reviewed_at"
            | "requested_at"
            | "decided_at"
    )
}

fn is_object_list(value: &Value) -> bool {
    matches!(value, Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_object))
}

fn push_section(sections: &mut Vec<String>, heading: Option<&str>, body: &str) {
    let mut section = heading.unwrap_or_default().to_owned();
    if !section.is_empty() && !body.is_empty() {
        section.push_str("\n\n");
    }
    section.push_str(body);
    sections.push(section);
}

fn inline(value: &Value) -> String {
    match value {
        Value::Null => "-".into(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => value.replace('\n', " "),
        Value::Array(values) if values.is_empty() => "(empty)".into(),
        Value::Object(values) if values.is_empty() => "(empty)".into(),
        Value::Array(values) if values.iter().any(Value::is_object) => {
            serde_json::to_string(value).expect("JSON value serializes")
        }
        Value::Array(values) => values.iter().map(inline).collect::<Vec<_>>().join(", "),
        Value::Object(_) => serde_json::to_string(value).expect("JSON value serializes"),
    }
}

fn label(name: &str) -> String {
    name.split('_')
        .map(|part| match part {
            "api" => "API".into(),
            "http" => "HTTP".into(),
            "id" => "ID".into(),
            "json" => "JSON".into(),
            "url" => "URL".into(),
            _ => {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn auth_status_uses_labels_instead_of_a_table() {
        let output = human_output(&json!({
            "authenticated": true,
            "base_url": "https://api.tokenchange.io/"
        }));
        assert_eq!(
            output,
            "Authenticated: true\nBase URL: https://api.tokenchange.io/"
        );
        assert!(!output.contains('┌'));
    }

    #[test]
    fn model_lists_keep_ids_copyable_and_omit_descriptions() {
        let model_id = "model-id-that-must-remain-on-one-line-without-wrapping";
        let output = human_output(&json!({
            "data": [{
                "id": model_id,
                "slug": "publisher/model",
                "name": "Presentation name omitted from compact lists",
                "description": "A very long description that does not belong in a table",
                "parameters": "70B",
                "capabilities": ["tools", "vision"],
                "has_free_endpoints": true,
                "has_uncensored_endpoints": false,
                "weights_url": "https://example.com/not-needed",
                "created_at": "2026-01-01T00:00:00Z",
                "updated_at": "2026-01-01T00:00:00Z"
            }],
            "next_cursor": null
        }));
        assert!(output.contains(model_id));
        assert!(output.contains("Model ID"));
        assert!(output.contains("70B"));
        assert!(output.contains("tools, vision"));
        assert!(output.contains("Free Endpoints"));
        assert!(output.contains("Uncensored Endpoints"));
        assert!(output.contains("true"));
        assert!(output.contains("false"));
        assert!(!output.contains("description"));
        assert!(!output.contains("weights"));
        assert!(!output.contains("created_at"));
    }

    #[test]
    fn model_details_do_not_use_a_table_or_print_secondary_metadata() {
        let model_id = "model-id-that-must-remain-on-one-line-without-wrapping";
        let output = human_output(&json!({
            "id": model_id,
            "slug": "publisher/model",
            "description": "Only available in JSON",
            "has_free_endpoints": true,
            "has_uncensored_endpoints": false,
            "weights_url": "https://example.com/not-needed",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z"
        }));
        assert!(output.contains(&format!("ID: {model_id}")));
        assert!(output.contains("Slug: publisher/model"));
        assert!(output.contains("Has Free Endpoints: true"));
        assert!(output.contains("Has Uncensored Endpoints: false"));
        assert!(!output.contains("description"));
        assert!(!output.contains("Only available"));
        assert!(!output.contains('┌'));
    }

    #[test]
    fn created_keys_print_the_secret_on_its_own_line() {
        let output = human_output(&json!({
            "key": {"id": "key-1", "name": "deploy", "prefix": "ask_test", "scope": "all"},
            "secret": "ask_secret-value"
        }));
        assert!(output.starts_with("Secret: ask_secret-value\n\nKey\n"));
        assert!(output.contains("ID: key-1"));
        assert!(!output.contains('┌'));
    }

    #[test]
    fn microcredits_render_as_grouped_whole_credits() {
        assert_eq!(format_credits(0), "0");
        assert_eq!(format_credits(1_000_000), "1");
        assert_eq!(format_credits(4_425_214_715), "4,425.214715");
        assert_eq!(format_credits(1_500_000), "1.5");
        assert_eq!(format_credits(-2_000_000), "-2");
        assert_eq!(format_credits(500_000), "0.5");
    }

    #[test]
    fn balance_detail_shows_credits_and_hides_raw_micro() {
        let output = human_output(&json!({
            "balance_micro": 4_425_214_715_i64,
            "currency": "CREDITS"
        }));
        assert!(output.contains("Balance: 4,425.214715"));
        assert!(!output.contains("Balance Micro"));
        assert!(!output.contains("4425214715"));
    }

    #[test]
    fn transaction_amounts_render_as_credits() {
        let output = human_output(&json!({
            "data": [{
                "id": "txn-1",
                "kind": "spend",
                "amount_micro": -1_500_000_i64,
                "balance_after_micro": 2_000_000_i64,
                "created_at": "2026-01-01T00:00:00Z"
            }]
        }));
        assert!(output.contains("-1.5"));
        assert!(output.contains('2'));
        assert!(!output.contains("1500000"));
        assert!(!output.contains("(micro)"));
    }

    #[test]
    fn transactions_show_model_and_endpoint_when_present() {
        let output = human_output_with_view(
            &json!({
                "data": [{
                    "id": "txn-1",
                    "kind": "spend",
                    "model_id": "llama-3.1-8b",
                    "endpoint_id": "ep-abc",
                    "amount_micro": -1_500_000_i64,
                    "balance_after_micro": 2_000_000_i64,
                    "created_at": "2026-01-01T00:00:00Z"
                }]
            }),
            OutputView::Transactions,
        );
        assert!(output.contains("Model"));
        assert!(output.contains("Endpoint"));
        assert!(output.contains("llama-3.1-8b"));
        assert!(output.contains("ep-abc"));
    }

    #[test]
    fn pricing_is_flattened_in_endpoint_lists() {
        let output = human_output(&json!({
            "data": [{
                "id": "endpoint-1",
                "model_id": "model-1",
                "pricing": {"input_per_million": "0.5", "output_per_million": "2"},
                "availability": "up"
            }]
        }));
        assert!(output.contains("Input $/M"));
        assert!(output.contains("0.5"));
        assert!(output.contains("Output $/M"));
        assert!(output.contains('2'));
        assert!(!output.contains("pricing"));
    }

    #[test]
    fn key_lists_render_prefix_for_both_prefix_and_key_prefix_fields() {
        for field in ["prefix", "key_prefix"] {
            let output = human_output_with_view(
                &json!({
                    "data": [{
                        "id": "key-1",
                        "name": "deploy",
                        "scope": "all",
                        field: "ask_abc123",
                        "expires_at": null
                    }]
                }),
                OutputView::Keys,
            );
            assert!(output.contains("Key ID"), "missing Key ID for {field}");
            assert!(output.contains("ask_abc123"), "missing prefix for {field}");
        }
    }

    #[test]
    fn endpoint_detail_preserves_validation_and_price_change_fields() {
        let output = human_output_with_view(
            &json!({
                "id": "endpoint-1",
                "validated_at": "2026-12-14T00:00:00Z",
                "requested_at": "2026-12-13T00:00:00Z",
                "metrics": {"ttft_ms": 120},
                "latency_micro": 500_000
            }),
            OutputView::EndpointDetail,
        );
        assert!(output.contains("Validated At: 2026-12-14T00:00:00Z"));
        assert!(output.contains("Requested At: 2026-12-13T00:00:00Z"));
        assert!(output.contains("Ttft Ms: 120"));
        assert!(output.contains("Latency Micro: 500000"));
    }
}
