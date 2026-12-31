//! Pattern: Facade (one run to a folder: the deployed rows are read from the old index and guard the run, a red run writes nothing, and the
//! folder appears all at once or not at all).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fs_tool_index_generator::{
    class_file, import_triples, read_index_dir, render_dropped_file, rows_of_index,
};

use crate::config::config_json;
use crate::gh::Gh;
use crate::git::OriginReader;
use crate::prune_step::prune_run;
use crate::pruning::{dropped_list, guards, keep_set, Pruning};
use crate::run::generate_index;
use crate::site_manifest::{manifest_text, MANIFEST_NAME};

/// Why a run did not finish: the three outcomes a caller (a workflow) must tell apart.
#[derive(Debug, PartialEq, Eq)]
pub enum RunError {
    /// GitHub could not be asked (the API failed, the rate limit, no network): not a difference, the night does not count.
    CouldNotAsk(String),
    /// The run was asked and the answer is a refusal: a red repo or version, a changed or vanished deployed row, bad lists, a folder that is not empty.
    Red(String),
}

impl RunError {
    /// `could-not-ask` or `red`: the `result=` word of the summary line.
    #[must_use]
    pub fn word(&self) -> &'static str {
        match self {
            Self::CouldNotAsk(_) => "could-not-ask",
            Self::Red(_) => "red",
        }
    }
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CouldNotAsk(why) | Self::Red(why) => f.write_str(why),
        }
    }
}

impl From<String> for RunError {
    fn from(why: String) -> Self {
        Self::Red(why)
    }
}

/// The summary of a finished run.
#[derive(Debug)]
pub struct Written {
    /// Index files written.
    pub files: usize,
    /// Releases and assets the collection refused.
    pub refused: usize,
    /// The first of those refusals as text lines (`repo tag: reason`), at most [`SHOWN_REFUSALS`].
    pub reasons: Vec<String>,
    /// The commit of the tool's `origin/main` the lists were read at.
    pub tool_commit: String,
    /// The commit of the old index the import list names.
    pub import_commit: String,
    /// Versions the locks rule left out of the files (0 without locks).
    pub dropped: usize,
    /// The named lines of the versions the locks rule pruned BEFORE any index served them (`pruned before serving: <name> <version> (newer <top>)`): they are no
    /// entry of the dropped file, which holds only versions the old index holds.
    pub unserved: Vec<String>,
    /// The dropped file: `name version sha256` of every version the locks rule left out that the old index holds (empty without locks).
    pub dropped_list: String,
    /// The `[[crate]]` entries of every imported version of the files (name, version, sha256 of the old index row): the text for the import list of the
    /// publish repo.
    pub import_triples: String,
}

/// How many refusals the summary names.
pub const SHOWN_REFUSALS: usize = 12;

/// Runs the generator with the rows of `old_index` as the deployed rows (a version that is there may not change its checksum: that is RED) and
/// writes the files into `out` (empty or missing), plus the `config.json` of the registry at the address of the data file. With `pruning` the files
/// hold only the versions a live lock names, the versions the last deployed index served and the newest of every compatible series; the deployed-row
/// guard still looks at the FULL run first.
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
    pruning: Option<&Pruning>,
) -> Result<Written, RunError> {
    empty_or_missing(out)?;
    let guards = guards(rows_of_index(&read_index_dir(old_index)?)?, pruning)?;
    let run = generate_index(origin, gh, scratch, old_index, &guards.previous)?;
    if !run.report.red.is_empty() {
        return Err(RunError::Red(format!(
            "RED, nothing written: {:?}",
            run.report.red
        )));
    }
    // a deployed row that this run does not produce would vanish from the index: that is RED too, never a silent drop
    let missing: Vec<String> = guards
        .required
        .iter()
        .filter(|(name, version)| {
            !run.report
                .rows
                .get(name)
                .is_some_and(|rows| rows.iter().any(|r| &r.vers == version))
        })
        .map(|(name, version)| format!("{name} {version}"))
        .collect();
    if !missing.is_empty() {
        return Err(RunError::Red(format!(
            "RED, nothing written: {} deployed versions are missing from the run, first: {:?}",
            missing.len(),
            missing.iter().take(5).collect::<Vec<_>>()
        )));
    }
    let keep = pruning.map(keep_set);
    let (report, dropped_now, unserved) = prune_run(run.report, keep.as_ref())?;
    let newly = dropped_now.len();
    let dropped = dropped_list(pruning, &report, dropped_now)?;
    let mut files = report.files.clone();
    // The class of every .crate is written by the producer and named in the manifest: the publish step never infers it.
    files.insert(
        "crates-class.tsv".to_string(),
        class_file(&report, &run.import_commit)?,
    );
    let triples = import_triples(&report)?;
    files.insert(
        "config.json".to_string(),
        config_json(&run.registry_address)?,
    );
    let manifest = manifest_text(&files);
    files.insert(MANIFEST_NAME.to_string(), manifest);
    write_all_or_nothing(out, &files)?;
    Ok(Written {
        files: files.len(),
        refused: run.refusals.len(),
        reasons: run
            .refusals
            .iter()
            .take(SHOWN_REFUSALS)
            .map(|r| plain(&format!("{} {}: {}", r.repo, r.tag, r.what)))
            .collect(),
        tool_commit: run.tool_commit,
        import_commit: run.import_commit,
        dropped: newly,
        unserved,
        dropped_list: render_dropped_file(&dropped),
        import_triples: triples,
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

/// GitHub text (a tag name, a reason that quotes one) is printed to a terminal: every control character becomes `?`, so no escape sequence gets
/// through.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || is_bidi_format(c) {
                '?'
            } else {
                c
            }
        })
        .collect()
}

/// The bidirectional format characters (U+202A-202E, U+2066-2069, and the marks U+200E, U+200F, U+061C): they reorder printed text.
fn is_bidi_format(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}')
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn plain_maps_control_and_bidi_format_characters() {
        assert_eq!(plain("a\u{1b}[31mb"), "a?[31mb");
        assert_eq!(plain("x\u{202E}evil\u{2066}y\u{200F}"), "x?evil?y?");
        assert_eq!(plain("ordinary text"), "ordinary text");
    }
}
