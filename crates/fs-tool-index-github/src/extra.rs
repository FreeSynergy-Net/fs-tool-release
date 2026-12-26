//! Pattern: Facade (the extra import list of one run: read with the other lists, proven against the old index, handed to the import path as plain import rows).

use std::path::Path;

use std::path::PathBuf;

use fs_tool_index_generator::{check_extra, CrateDir, CrateFiles, ExtraRow, ImportRow};

use crate::download::MAX_CRATE_BYTES;

use crate::old_index_history::GitOldIndex;
use crate::tool_data::ToolData;

/// The rows of `data/expected-additions.toml`, proven against the history of the old index in `import_dir`. They are meant to be appended to the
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

/// The `.crate` files of the imports: from the old index folder, EXCEPT the extra rows, whose file was added by a LATER commit than the one the folder is at
/// (the nightly checks the old index out at the import source): those are read from the git tree of the row's own commit. The caller recomputes the
/// checksum of whatever comes back, so a wrong file is refused there.
#[derive(Debug)]
pub struct ExtraCrateFiles {
    dir: CrateDir,
    history: GitOldIndex,
    rows: Vec<ExtraRow>,
}

impl ExtraCrateFiles {
    /// Files from `import_dir`, except those of `rows`, which come from the history in the same folder.
    #[must_use]
    pub fn new(git: &Path, import_dir: &Path, rows: Vec<ExtraRow>) -> Self {
        Self {
            dir: CrateDir(PathBuf::from(import_dir)),
            history: GitOldIndex::new(git, import_dir),
            rows,
        }
    }
}

impl CrateFiles for ExtraCrateFiles {
    fn bytes(&self, name: &str, version: &str) -> Option<Vec<u8>> {
        match self
            .rows
            .iter()
            .find(|r| r.name == name && r.version == version)
        {
            Some(row) => self
                .history
                .blob_at(
                    &row.index_commit,
                    &format!("crates/{name}/{name}-{version}.crate"),
                    MAX_CRATE_BYTES,
                )
                .ok()
                .flatten(),
            None => self.dir.bytes(name, version),
        }
    }
}
