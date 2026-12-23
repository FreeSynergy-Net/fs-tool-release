//! Pattern: Specification (is this index folder equal to that one: the rows, not the file bytes of the repo).

use std::path::Path;

use fs_tool_index_generator::{compare, read_index_dir};

/// The result of a comparison, for the text and for the one machine-readable line.
#[derive(Debug)]
pub struct Compared {
    /// Every row equal and at least one row compared.
    pub equal: bool,
    /// Rows compared, rows in the reference, differing rows.
    pub rows: usize,
    pub reference_rows: usize,
    pub different: usize,
    /// The words for people.
    pub text: String,
}

impl Compared {
    /// `result=equal|different rows=N reference_rows=N different=N`, the last line of the output.
    #[must_use]
    pub fn line(&self, reference_commit: &str) -> String {
        format!(
            "result={} rows={} reference_rows={} different={} reference_commit={reference_commit}",
            if self.equal { "equal" } else { "different" },
            self.rows,
            self.reference_rows,
            self.different
        )
    }
}

/// Compares two index folders.
///
/// # Errors
/// A folder that cannot be read.
pub fn compare_dirs(generated: &Path, reference: &Path) -> Result<Compared, String> {
    let result = compare(&read_index_dir(generated)?, &read_index_dir(reference)?);
    let summary = format!(
        "{} rows compared, {} in the reference, {} differing, config.json: {}",
        result.rows,
        result.reference_rows,
        result.differing_rows.len(),
        result.config_note.as_deref().unwrap_or("equal")
    );
    let equal = result.rows_equal();
    let text = if equal {
        format!("EQUAL: {summary}")
    } else {
        format!(
            "NOT EQUAL: {summary}; first problems: {:?}",
            result.differing_rows.iter().take(3).collect::<Vec<_>>()
        )
    };
    Ok(Compared {
        equal,
        rows: result.rows,
        reference_rows: result.reference_rows,
        different: result.differing_rows.len(),
        text,
    })
}
