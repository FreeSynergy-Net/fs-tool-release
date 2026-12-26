//! Pattern: Facade (the extra import list of one run: read with the other lists, proven against the old index, handed to the import path as plain import rows).

use std::path::Path;

use fs_tool_index_generator::{check_extra, ImportRow};

use crate::old_index_history::GitOldIndex;
use crate::tool_data::ToolData;

/// The rows of `data/crate-import-extra.toml`, proven against the history of the old index in `import_dir`. They are meant to be appended to the
/// import list; the combine rule (imported AND attested is red) then covers them like any import.
///
/// # Errors
/// Any refusal of the proof, all of them named (a run with one unproven extra row is red, never partly green).
pub fn proven_extras(
    data: &ToolData,
    git: &Path,
    import_dir: &Path,
) -> Result<Vec<ImportRow>, String> {
    check_extra(
        &data.extra,
        &data.import_commit,
        &data.extra_freeze,
        &data.lists.imports,
        &GitOldIndex::new(git, import_dir),
    )
    .map_err(|refused| {
        let lines: Vec<String> = refused
            .iter()
            .map(|((name, version), why)| format!("{name} {version}: {why}"))
            .collect();
        format!("the extra import list is refused: {}", lines.join("; "))
    })
}
