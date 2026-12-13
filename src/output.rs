use std::io::{self, Write};

use serde::Serialize;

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
