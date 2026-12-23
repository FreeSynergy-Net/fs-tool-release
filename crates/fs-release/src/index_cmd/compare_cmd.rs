//! Pattern: Specification (is this index folder equal to that one: the rows, not the file bytes of the repo).

use std::path::Path;

use fs_tool_index_generator::{compare, read_index_dir};

/// The summary line when every row of the two folders is equal.
///
/// # Errors
/// A folder that cannot be read, no row at all, or at least one differing row (the first ones are named).
pub fn compare_dirs(generated: &Path, reference: &Path) -> Result<String, String> {
    let result = compare(&read_index_dir(generated)?, &read_index_dir(reference)?);
    let summary = format!(
        "{} rows compared, {} in the reference, {} differing, config.json: {}",
        result.rows,
        result.reference_rows,
        result.differing_rows.len(),
        result.config_note.as_deref().unwrap_or("equal")
    );
    if result.rows_equal() {
        Ok(format!("EQUAL: {summary}"))
    } else {
        Err(format!(
            "NOT EQUAL: {summary}; first problems: {:?}",
            result.differing_rows.iter().take(3).collect::<Vec<_>>()
        ))
    }
}
