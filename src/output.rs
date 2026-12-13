use std::collections::BTreeSet;
use std::io::{self, Write};

use comfy_table::{ContentArrangement, Table, presets::UTF8_FULL};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::Error;

/// Write a JSON response to standard output.
///
/// # Errors
///
/// Returns an error when JSON serialization or writing to standard output fails.
pub fn print_json<T: Serialize>(value: &T, compact: bool) -> Result<(), Error> {
    let stdout = io::stdout();
    let mut output = stdout.lock();
    if compact {
        serde_json::to_writer(&mut output, value)?;
    } else {
        serde_json::to_writer_pretty(&mut output, value)?;
    }
    output.write_all(b"\n")?;
    output.flush()?;
    Ok(())
}

/// Write a human-readable representation of a response to standard output.
///
/// # Errors
///
/// Returns an error when response conversion or writing to standard output fails.
pub fn print_human<T: Serialize>(value: &T) -> Result<(), Error> {
    let value = serde_json::to_value(value)?;
    let mut sections = Vec::new();
    render_value(&value, None, &mut sections);

    let stdout = io::stdout();
    let mut output = stdout.lock();
    if !sections.is_empty() {
        output.write_all(sections.join("\n\n").as_bytes())?;
        output.write_all(b"\n")?;
    }
    output.flush()?;
    Ok(())
}

fn is_object_list(value: &Value) -> bool {
    matches!(value, Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_object))
}

fn render_value(value: &Value, heading: Option<&str>, sections: &mut Vec<String>) {
    match value {
        Value::Object(object) => render_object(object, heading, sections),
        Value::Array(values) if is_object_list(value) => {
            let table = record_table(values);
            push_section(sections, heading, &table.to_string());
        }
        _ => push_section(sections, heading, &inline(value)),
    }
}

fn render_object(object: &Map<String, Value>, heading: Option<&str>, sections: &mut Vec<String>) {
    let summary: Vec<_> = object
        .iter()
        .filter(|(_, value)| !matches!(value, Value::Object(_) | Value::Array(_)))
        .collect();
    let array_summaries: Vec<_> = object
        .iter()
        .filter(|(_, value)| {
            matches!(value, Value::Array(items) if items.iter().all(|item| !item.is_object()))
        })
        .collect();

    if !summary.is_empty() || !array_summaries.is_empty() {
        let mut table = table();
        table.set_header(["Field", "Value"]);
        for (name, value) in summary.into_iter().chain(array_summaries) {
            table.add_row([label(name), inline(value)]);
        }
        push_section(sections, heading, &table.to_string());
    } else if heading.is_some() {
        push_section(sections, heading, "");
    }

    for (name, value) in object {
        match value {
            Value::Object(nested) => {
                let heading = label(name);
                render_object(nested, Some(&heading), sections);
            }
            Value::Array(items) if is_object_list(value) => {
                let table = record_table(items);
                let heading = label(name);
                push_section(sections, Some(&heading), &table.to_string());
            }
            _ => {}
        }
    }
}

fn record_table(values: &[Value]) -> Table {
    let columns: BTreeSet<String> = values
        .iter()
        .filter_map(Value::as_object)
        .flat_map(Map::keys)
        .cloned()
        .collect();
    let mut table = table();
    table.set_header(columns.iter().map(|name| label(name)));

    for value in values {
        if let Some(object) = value.as_object() {
            table.add_row(
                columns
                    .iter()
                    .map(|name| object.get(name).map_or_else(|| "-".into(), inline)),
            );
        }
    }
    table
}

fn table() -> Table {
    let mut table = Table::new();
    table
        .load_style(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic);
    table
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

    fn format_human(value: &Value) -> String {
        let mut sections = Vec::new();
        render_value(value, None, &mut sections);
        sections.join("\n\n")
    }

    #[test]
    fn formats_identity_with_tables_and_nested_records() {
        let output = format_human(&json!({
            "authenticated": true,
            "base_url": "https://api.tokenchange.io/",
            "identity": {
                "user_id": "user-1",
                "token_id": "token-1",
                "scopes": ["models:read"]
            }
        }));
        assert!(output.contains("Authenticated"));
        assert!(output.contains("Base URL"));
        assert!(output.contains("Identity"));
        assert!(output.contains("User ID"));
        assert!(output.contains("Token ID"));
        assert!(output.contains("models:read"));
        assert!(output.contains("┌"));
    }

    #[test]
    fn formats_object_lists_as_record_tables() {
        let output = format_human(&json!({
            "data": [
                {"user_id": "user-1", "token_id": "token-1"},
                {"user_id": "user-2", "token_id": "token-2"}
            ],
            "next_cursor": null
        }));
        assert!(output.contains("Data"));
        assert!(output.contains("Token ID"));
        assert!(output.contains("User ID"));
        assert!(output.contains("user-1"));
        assert!(output.contains("token-2"));
        assert!(output.contains("Next Cursor"));
    }
}
