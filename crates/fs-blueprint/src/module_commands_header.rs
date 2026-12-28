//! Pattern: Specification (the header of a module sheet: the two words the kit reader of the sheet requires, checked here and taken off before the sheet is read).
//!
//! `format = "fsp/1"` and `role = "module"` are what the kit reader (`fs-format-fsp`) requires at the top of a sheet. Both keys are optional (a sheet without them stays
//! valid: one reader, no second variant), the only word of each is the one listed here, and neither is part of the published `commands.json`.

use toml::{Table, Value};

/// The header keys and their one allowed word.
const HEADER: &[(&str, &str)] = &[("format", "fsp/1"), ("role", "module")];

/// Checks the header keys of the sheet and removes them from the table.
///
/// # Errors
/// A header key whose value is not exactly its allowed word (the text names the word).
pub(crate) fn take(doc: &mut Table) -> Result<(), String> {
    for (key, word) in HEADER {
        match doc.remove(*key) {
            None => {}
            Some(Value::String(s)) if s == *word => {}
            Some(_) => {
                return Err(format!(
                    "top level: `{key}` has the wrong form (allowed: {word})"
                ));
            }
        }
    }
    Ok(())
}
