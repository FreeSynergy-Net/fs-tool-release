//! Pattern: Facade (the workflow word `samples.make` on the command line: the module folder and the descriptions in, the library behind it).
//!
//! `samples.make FOLDER [--description FILE]... [--check]` reads `FOLDER/catalog/commands.json` (the sheet, made by the blueprint tool
//! from `commands.toml` before this step) and the `[sample]` wishes of each description, and writes `FOLDER/samples.toml`, or with
//! `--check` only compares. Exit codes: 0 written or in order, 1 refused or drift, 2 wrong words. The second word, `samples.check`, is in
//! [`crate::cli_check`].

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::limits::{DESCRIPTION_TEXT_MAX, SHEET_TEXT_MAX};
use crate::{check, make, read_wishes, Drift, MakeError, MakeInput, NoGenerator, Sheet};

/// The workflow word of this tool.
pub const WORD: &str = "samples.make";

/// The words after the program name.
struct Words {
    folder: PathBuf,
    descriptions: Vec<PathBuf>,
    check: bool,
}

fn parse(words: &[String]) -> Result<Words, String> {
    let mut it = words.iter();
    match it.next() {
        Some(word) if word == WORD => {}
        Some(other) => {
            return Err(format!(
                "unknown word {other}, the words are {WORD} and {}",
                crate::cli_check::CHECK_WORD
            ))
        }
        None => {
            return Err(format!(
                "no word, the words are {WORD} and {}",
                crate::cli_check::CHECK_WORD
            ))
        }
    }
    let (mut folder, mut descriptions, mut check) = (None, Vec::new(), false);
    while let Some(word) = it.next() {
        match word.as_str() {
            "--check" => check = true,
            "--description" => descriptions.push(PathBuf::from(
                it.next().ok_or("--description needs a file")?,
            )),
            other if !other.starts_with("--") && folder.is_none() => {
                folder = Some(PathBuf::from(other));
            }
            other => return Err(format!("unknown word {other}")),
        }
    }
    Ok(Words {
        folder: folder.ok_or("samples.make needs the module folder")?,
        descriptions,
        check,
    })
}

/// The text of `path`, at most `limit` + 1 bytes (one byte more, so the size check of the reader refuses a bigger file); `None`: no file.
pub(crate) fn bounded(path: &Path, limit: usize) -> Result<Option<String>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut text = String::new();
    let most = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    file.take(most)
        .read_to_string(&mut text)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Some(text))
}

fn refused(out: &mut dyn Write, e: &MakeError) -> i32 {
    drop(writeln!(out, "RED {WORD}: {e}"));
    1
}

/// Runs the word over `words` (the program name left out), writing the lines to `out`.
///
/// # Errors
/// A wrong word (exit code 2 for the caller), or a file that cannot be read or written.
pub fn run(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    if words.first().map(String::as_str) == Some(crate::cli_check::CHECK_WORD) {
        return crate::cli_check::run(words.get(1..).unwrap_or_default(), out);
    }
    let words = parse(words)?;
    let sheet_path = words.folder.join("catalog").join("commands.json");
    let sheet_text = bounded(&sheet_path, SHEET_TEXT_MAX)?.ok_or_else(|| {
        format!(
            "{}: no sheet (run the blueprint tool first)",
            sheet_path.display()
        )
    })?;
    let sheet = match Sheet::from_catalog(&sheet_text) {
        Ok(sheet) => sheet,
        Err(e) => return Ok(refused(out, &e)),
    };
    let mut wishes = Vec::new();
    for path in &words.descriptions {
        let text = bounded(path, DESCRIPTION_TEXT_MAX)?
            .ok_or_else(|| format!("{}: no such description", path.display()))?;
        match read_wishes(&text, &sheet) {
            Ok(found) => wishes.extend(found),
            Err(e) => return Ok(refused(out, &e)),
        }
    }
    let input = MakeInput {
        sheet: &sheet,
        wishes: &wishes,
        people: &[],
        maker: &NoGenerator,
    };
    let target = words.folder.join("samples.toml");
    if words.check {
        let existing = bounded(&target, crate::limits::OUTPUT_MAX)?;
        return Ok(match check(existing.as_deref(), &input) {
            Ok(Drift::Same) => {
                drop(writeln!(out, "GREEN {WORD} --check: {}", target.display()));
                0
            }
            Ok(Drift::Missing) => {
                drop(writeln!(
                    out,
                    "RED {WORD} --check: {} is missing",
                    target.display()
                ));
                1
            }
            Ok(Drift::Changed {
                line,
                wanted,
                found,
            }) => {
                drop(writeln!(
                    out,
                    "RED {WORD} --check: {} line {line}: wanted `{wanted}`, found `{found}`",
                    target.display()
                ));
                1
            }
            Err(e) => refused(out, &e),
        });
    }
    let text = match make(&input) {
        Ok(text) => text,
        Err(e) => return Ok(refused(out, &e)),
    };
    std::fs::write(&target, &text).map_err(|e| format!("{}: {e}", target.display()))?;
    drop(writeln!(
        out,
        "GREEN {WORD}: {} bytes to {}",
        text.len(),
        target.display()
    ));
    Ok(0)
}
