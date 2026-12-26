//! Pattern: Specification (is this index folder equal to that one: the rows, not the file bytes of the repo).

use std::path::Path;

use fs_tool_index_generator::{compare_expecting, parse_additions_file, read_index_dir, Expected};

/// The result of a comparison, for the text and for the one machine-readable line.
#[derive(Debug)]
pub struct Compared {
    /// Every row equal and at least one row compared.
    pub equal: bool,
    /// Rows compared, rows in the reference, differing rows.
    pub rows: usize,
    pub reference_rows: usize,
    pub different: usize,
    /// Generated-only rows that the expected-additions list accepted.
    pub expected: usize,
    /// The words for people.
    pub text: String,
}

impl Compared {
    /// `result=equal|different rows=N reference_rows=N different=N`, the last line of the output.
    #[must_use]
    pub fn line(&self, reference_commit: &str) -> String {
        format!(
            "result={} rows={} reference_rows={} different={} expected={} reference_commit={reference_commit}",
            if self.equal { "equal" } else { "different" },
            self.rows,
            self.reference_rows,
            self.different,
            self.expected
        )
    }
}

fn expected_of(file: Option<&Path>) -> Result<Vec<Expected>, String> {
    let Some(file) = file else {
        return Ok(Vec::new());
    };
    let text = std::fs::read_to_string(file).map_err(|e| {
        format!(
            "the expected additions {} cannot be read: {e}",
            file.display()
        )
    })?;
    let additions = parse_additions_file(&text)?;
    let entry = |name: &String, version: &String, sha256: &String| Expected {
        name: name.clone(),
        version: version.clone(),
        sha256: sha256.clone(),
    };
    Ok(additions
        .old_index
        .iter()
        .map(|r| entry(&r.name, &r.version, &r.sha256))
        .chain(
            additions
                .attested
                .iter()
                .map(|r| entry(&r.name, &r.version, &r.sha256)),
        )
        .collect())
}

/// Compares two index folders; `additions` is the expected-additions file, when the comparison may expect generated-only rows.
///
/// # Errors
/// A folder that cannot be read, or an additions file that cannot be read or is not valid.
pub fn compare_dirs(
    generated: &Path,
    reference: &Path,
    additions: Option<&Path>,
) -> Result<Compared, String> {
    let result = compare_expecting(
        &read_index_dir(generated)?,
        &read_index_dir(reference)?,
        &expected_of(additions)?,
    );
    let summary = format!(
        "{} rows compared, {} in the reference, {} expected additions, {} differing, config.json: {}",
        result.rows,
        result.reference_rows,
        result.expected_rows,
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
        expected: result.expected_rows,
        text,
    })
}
