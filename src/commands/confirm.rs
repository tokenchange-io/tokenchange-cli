use std::io::{self, IsTerminal, Write};

use crate::error::Error;

/// Require confirmation before a destructive, irreversible action.
///
/// Confirmation is skipped when `assume_yes` is set. When standard input is not an interactive
/// terminal, the action is refused unless `assume_yes` is set, so non-interactive scripts must opt
/// in explicitly with `--yes` rather than hang or proceed silently.
///
/// # Errors
///
/// Returns [`Error::Cancelled`] when the action is declined or cannot be confirmed, or an I/O error
/// when the prompt cannot be read or written.
pub fn require(prompt: &str, assume_yes: bool) -> Result<(), Error> {
    if assume_yes {
        return Ok(());
    }
    if !io::stdin().is_terminal() {
        return Err(Error::Cancelled);
    }
    confirm(prompt, &mut io::stdin().lock(), &mut io::stderr().lock())
}

fn confirm<R: io::BufRead, W: Write>(
    prompt: &str,
    reader: &mut R,
    writer: &mut W,
) -> Result<(), Error> {
    write!(writer, "{prompt} [y/N]: ")?;
    writer.flush()?;

    let mut answer = String::new();
    if reader.read_line(&mut answer)? == 0 {
        return Err(Error::Cancelled);
    }

    if matches!(answer.trim(), "y" | "Y" | "yes" | "YES" | "Yes") {
        Ok(())
    } else {
        Err(Error::Cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assume_yes_skips_the_prompt() {
        require("delete it?", true).expect("assume-yes should not prompt");
    }

    #[test]
    fn affirmative_answers_are_accepted() {
        for answer in ["y\n", "Y\n", "yes\n", "YES\n"] {
            let mut output = Vec::new();
            confirm("delete it?", &mut answer.as_bytes(), &mut output).expect("should confirm");
            assert!(String::from_utf8_lossy(&output).contains("delete it? [y/N]:"));
        }
    }

    #[test]
    fn other_answers_are_cancelled() {
        for answer in ["", "n\n", "no\n", "maybe\n", "\n"] {
            let mut output = Vec::new();
            let result = confirm("delete it?", &mut answer.as_bytes(), &mut output);
            assert!(matches!(result, Err(Error::Cancelled)));
        }
    }
}
