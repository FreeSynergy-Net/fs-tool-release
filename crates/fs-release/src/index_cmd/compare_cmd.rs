//! Pattern: Specification (is this index folder equal to that one: the rows, not the file bytes of the repo).

use std::path::Path;

use fs_tool_index_generator::{
    compare_pruned, parse_additions_file, parse_dropped_file, read_index_dir, Expected,
};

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
    /// Reference-only rows that the dropped list accepted.
    pub dropped: usize,
    /// The words for people.
    pub text: String,
}

impl Compared {
    /// `result=equal|different rows=N reference_rows=N different=N`, the last line of the output.
    #[must_use]
    pub fn line(&self, reference_commit: &str) -> String {
        format!(
            "result={} rows={} reference_rows={} different={} expected={} dropped={} reference_commit={reference_commit}",
            if self.equal { "equal" } else { "different" },
            self.rows,
            self.reference_rows,
            self.different,
            self.expected,
            self.dropped
        )
    }
}

fn dropped_of(file: Option<&Path>) -> Result<Vec<Expected>, String> {
    let Some(file) = file else {
        return Ok(Vec::new());
    };
    let text = std::fs::read_to_string(file)
        .map_err(|e| format!("the dropped list {} cannot be read: {e}", file.display()))?;
    Ok(parse_dropped_file(&text)
        .map_err(|why| format!("the dropped list {}: {why}", file.display()))?
        .into_iter()
        .map(|r| Expected {
            name: r.name,
            version: r.version,
            sha256: r.sha256,
        })
        .collect())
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
    dropped: Option<&Path>,
) -> Result<Compared, String> {
    let result = compare_pruned(
        &read_index_dir(generated)?,
        &read_index_dir(reference)?,
        &expected_of(additions)?,
        &dropped_of(dropped)?,
    );
    let summary = format!(
        "{} rows compared, {} in the reference, {} expected additions, {} dropped, {} differing, config.json: {}",
        result.rows,
        result.reference_rows,
        result.expected_rows,
        result.dropped_rows,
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
        dropped: result.dropped_rows,
        text,
    })
}
