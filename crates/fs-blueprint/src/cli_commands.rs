//! Pattern: Facade (the command `fs-blueprint commands`: generate `catalog/commands.json` of a module folder from its `commands.toml`, or only check it).

use crate::parent_source::{CiSignal, ParentSource, ProcessEnv};
use std::io::Write;
use std::path::PathBuf;

/// `commands [FOLDER] [--check] [--pkg-version V] [--parents-dir DIR] [--parent FILE]...`: the parents named by `extends` that this folder does not hold come from the `[[parents]]` pins of its `commands.toml`, resolved by module and version in DIR and checked against the pinned digest (the CI way). `--parent` is the `catalog/commands.json` of another module, a local-dev override without a pin, refused when the CI signal is set. FOLDER defaults to the current one. Exit codes: 0 written or in order, 1 refused, 2 wrong words.
///
/// # Errors
/// A wrong word.
pub(crate) fn run_commands(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    run_commands_in(words, out, &ProcessEnv)
}

/// [`run_commands`] with the CI signal given (a test says it).
///
/// # Errors
/// A wrong word, or `--parent` in the CI.
pub(crate) fn run_commands_in(
    words: &[String],
    out: &mut dyn Write,
    ci: &dyn CiSignal,
) -> Result<i32, String> {
    let (mut folder, mut check, mut given) = (None::<PathBuf>, false, None::<&str>);
    let mut compare = None::<PathBuf>;
    let mut sheet_answer = false;
    let mut hybrid_answer = false;
    let mut source = ParentSource::new(ci);
    let mut it = words.iter();
    while let Some(w) = it.next() {
        match w.as_str() {
            "--check" => check = true,
            "--sheet" => sheet_answer = true,
            "--hybrid" => hybrid_answer = true,
            "--compare" => {
                compare = Some(PathBuf::from(
                    it.next()
                        .ok_or("--compare needs the folder of the previous tag")?,
                ));
            }
            "--pkg-version" => {
                given = Some(it.next().ok_or("--pkg-version needs a value")?);
            }
            "--parent" => {
                let file = it.next().ok_or("--parent needs a file")?;
                source
                    .add_override(PathBuf::from(file))
                    .map_err(|r| r.to_string())?;
            }
            "--parents-dir" => {
                source.set_store(PathBuf::from(
                    it.next().ok_or("--parents-dir needs a folder")?,
                ));
            }
            other if !other.starts_with("--") && folder.is_none() => {
                folder = Some(PathBuf::from(other));
            }
            other => return Err(format!("unknown word {other}")),
        }
    }
    let folder = folder.unwrap_or_else(|| PathBuf::from("."));
    if hybrid_answer {
        return crate::module_hybrid::answer_hybrid(&folder, out);
    }
    if sheet_answer {
        return crate::module_sheet::answer(&folder, out);
    }
    if given.is_some() && folder.join("Cargo.toml").exists() {
        return Err("--pkg-version: the folder has a Cargo.toml, its version is the one".into());
    }
    if let Some(m) = crate::module_hybrid::code_inside_sheet(&folder) {
        drop(writeln!(out, "error: {m}"));
        return Ok(1);
    }
    let hybrid = crate::module_hybrid::hybrid_folder(&folder);
    let parents = match source.published(hybrid.as_ref().unwrap_or(&folder)) {
        Ok(p) => p,
        Err(m) => {
            drop(writeln!(out, "error: {m}"));
            return Ok(1);
        }
    };
    if let Some(prev) = compare {
        return crate::module_sheet::compare(&folder, &prev, &parents, out);
    }
    if hybrid.is_some() {
        if !check {
            drop(writeln!(out, "error: a hybrid module (sheet/ and Cargo crates) commits no catalog/commands.json: `fs-blueprint package module` generates it from sheet/ at package time"));
            return Ok(1);
        }
        return match crate::module_hybrid::check_hybrid(&folder, given, &parents) {
            Ok(()) => Ok(0),
            Err(m) => {
                drop(writeln!(out, "error: {m}"));
                Ok(1)
            }
        };
    }
    let sheet = crate::module_sheet::is_sheet(&folder);
    if sheet && !check {
        drop(writeln!(out, "error: a sheet module (commands.toml, no Cargo.toml) commits no catalog/commands.json: `fs-blueprint package module` generates it at package time"));
        return Ok(1);
    }
    let done = if sheet {
        crate::module_sheet::check(&folder, given, &parents)
    } else if check {
        crate::module_commands::check_with(&folder, given, &parents)
    } else {
        crate::module_commands::write_with(&folder, given, &parents)
    };
    match done {
        Ok(()) => Ok(0),
        Err(m) => {
            drop(writeln!(out, "error: {m}"));
            Ok(1)
        }
    }
}
