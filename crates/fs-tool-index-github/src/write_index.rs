//! Pattern: Facade (one run to a folder: the deployed rows are read from the old index and guard the run, a red run writes nothing, and the
//! folder appears all at once or not at all).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fs_tool_index_generator::{read_index_dir, rows_of_index};

use crate::gh::Gh;
use crate::git::OriginReader;
use crate::run::generate_index;

/// The summary of a finished run.
#[derive(Debug)]
pub struct Written {
    /// Index files written.
    pub files: usize,
    /// Releases and assets the collection refused.
    pub refused: usize,
}

/// Runs the generator with the rows of `old_index` as the deployed rows (a version that is there may not change its checksum: that is RED) and
/// writes the files into `out` (empty or missing).
///
/// # Errors
/// The output folder is not empty, the run fails, any repo or version is red (NOTHING is written), or a file cannot be written (the folder is not
/// left half-written).
pub fn generate_to_folder(
    origin: &OriginReader,
    gh: &Gh,
    scratch: &Path,
    old_index: &Path,
    out: &Path,
) -> Result<Written, String> {
    empty_or_missing(out)?;
    let previous = rows_of_index(&read_index_dir(old_index)?)?;
    let run = generate_index(origin, gh, scratch, old_index, &previous)?;
    if !run.report.red.is_empty() {
        return Err(format!("RED, nothing written: {:?}", run.report.red));
    }
    write_all_or_nothing(out, &run.report.files)?;
    Ok(Written {
        files: run.report.files.len(),
        refused: run.refusals.len(),
    })
}

fn empty_or_missing(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let mut entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if entries.next().is_some() {
        return Err(format!("the output folder {} is not empty", dir.display()));
    }
    Ok(())
}

/// Writes all files into a sibling folder and renames it to `out` at the end; any failure removes the sibling.
fn write_all_or_nothing(out: &Path, files: &BTreeMap<String, String>) -> Result<(), String> {
    let name = out
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("the output folder has no name")?;
    let temp: PathBuf = out.with_file_name(format!(".{name}.writing"));
    let _ = std::fs::remove_dir_all(&temp);
    let done = write_into(&temp, files).and_then(|()| {
        if out.exists() {
            std::fs::remove_dir(out).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        std::fs::rename(&temp, out).map_err(|e| format!("{}: {e}", out.display()))
    });
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&temp);
    }
    done
}

fn write_into(dir: &Path, files: &BTreeMap<String, String>) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (path, text) in files {
        let file = dir.join(path);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}

/// Writes `files` into `out` the all-or-nothing way (test hook of the same function the run uses).
///
/// # Errors
/// A file cannot be written; `out` does not exist afterwards.
pub fn write_files(out: &Path, files: &BTreeMap<String, String>) -> Result<(), String> {
    write_all_or_nothing(out, files)
}
