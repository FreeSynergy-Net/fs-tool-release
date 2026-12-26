//! Pattern: Facade (the workflow word `samples.check` on the command line: a module folder in, every fault of its sample file out).
//!
//! `samples.check FOLDER [--sheet FILE]` reads `FOLDER/samples.toml` (else `FOLDER/sheet/samples.toml`, and says which one it read; the
//! object host reads only the one at the package root) and the sheet `FOLDER/catalog/commands.json` (else `catalog/commands.json` beside
//! the sample file, or `--sheet FILE`). One line per fault, each naming the file, the table, the record and the fix. Exit codes: 0 the
//! host takes the file, 1 faults, 2 wrong words or a missing file.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::audit_file::FILES_FOLDER;
use crate::cli::bounded;
use crate::limits::{OUTPUT_MAX, SHEET_TEXT_MAX};
use crate::{audit, Sheet};

/// The workflow word that checks an existing sample file.
pub const CHECK_WORD: &str = "samples.check";

/// The places a sample file is looked for in a module folder, in this order.
pub const SAMPLE_PLACES: &[&str] = &["samples.toml", "sheet/samples.toml"];

fn parse(words: &[String]) -> Result<(PathBuf, Option<PathBuf>), String> {
    let (mut folder, mut sheet) = (None, None);
    let mut it = words.iter();
    while let Some(word) = it.next() {
        match word.as_str() {
            "--sheet" => sheet = Some(PathBuf::from(it.next().ok_or("--sheet needs a file")?)),
            other if !other.starts_with("--") && folder.is_none() => {
                folder = Some(PathBuf::from(other));
            }
            other => return Err(format!("unknown word {other}")),
        }
    }
    Ok((
        folder.ok_or("samples.check needs the module folder")?,
        sheet,
    ))
}

fn first_existing(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

/// Runs `samples.check` over `words` (the word itself left out), writing the lines to `out`.
///
/// # Errors
/// A wrong word, no sample file, no sheet, or a file that cannot be read (exit code 2 for the caller).
pub fn run(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let (folder, sheet_given) = parse(words)?;
    let places: Vec<PathBuf> = SAMPLE_PLACES.iter().map(|p| folder.join(p)).collect();
    let samples_path = first_existing(&places).ok_or_else(|| {
        format!(
            "{}: no samples.toml (looked at {})",
            folder.display(),
            SAMPLE_PLACES.join(", ")
        )
    })?;
    let beside = samples_path
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let sheet_path = match sheet_given {
        Some(path) => path,
        None => first_existing(&[
            folder.join("catalog/commands.json"),
            beside.join("catalog/commands.json"),
        ])
        .ok_or_else(|| {
            format!(
                "{}: no catalog/commands.json (run the blueprint tool first, or give --sheet)",
                folder.display()
            )
        })?,
    };
    let sheet_text = bounded(&sheet_path, SHEET_TEXT_MAX)?
        .ok_or_else(|| format!("{}: no sheet", sheet_path.display()))?;
    let sheet = match Sheet::from_catalog(&sheet_text) {
        Ok(sheet) => sheet,
        Err(e) => {
            drop(writeln!(
                out,
                "RED {CHECK_WORD}: {}: {e}",
                sheet_path.display()
            ));
            return Ok(1);
        }
    };
    let text = bounded(&samples_path, OUTPUT_MAX)?
        .ok_or_else(|| format!("{}: no samples.toml", samples_path.display()))?;
    drop(writeln!(
        out,
        "{CHECK_WORD}: read {} (sheet {})",
        samples_path.display(),
        sheet_path.display()
    ));
    let findings = audit(&text, &sheet, &beside.join(FILES_FOLDER));
    for finding in &findings {
        drop(writeln!(out, "{}: {finding}", samples_path.display()));
    }
    if findings.is_empty() {
        drop(writeln!(
            out,
            "GREEN {CHECK_WORD}: {}",
            samples_path.display()
        ));
        Ok(0)
    } else {
        drop(writeln!(
            out,
            "RED {CHECK_WORD}: {} faults in {}",
            findings.len(),
            samples_path.display()
        ));
        Ok(1)
    }
}
