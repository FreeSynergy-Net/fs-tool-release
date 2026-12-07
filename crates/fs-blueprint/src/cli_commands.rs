//! Pattern: Facade (the command `fs-blueprint commands`: generate `catalog/commands.json` of a module folder from its `commands.toml`, or only check it).

use std::io::Write;
use std::path::PathBuf;

/// `commands [FOLDER] [--check] [--pkg-version V]`: FOLDER defaults to the current one. Exit codes: 0 written or in order, 1 refused, 2 wrong words.
///
/// # Errors
/// A wrong word.
pub(crate) fn run_commands(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let (mut folder, mut check, mut given) = (None::<PathBuf>, false, None::<&str>);
    let mut it = words.iter();
    while let Some(w) = it.next() {
        match w.as_str() {
            "--check" => check = true,
            "--pkg-version" => {
                given = Some(it.next().ok_or("--pkg-version needs a value")?);
            }
            other if !other.starts_with("--") && folder.is_none() => {
                folder = Some(PathBuf::from(other));
            }
            other => return Err(format!("unknown word {other}")),
        }
    }
    let folder = folder.unwrap_or_else(|| PathBuf::from("."));
    if given.is_some() && folder.join("Cargo.toml").exists() {
        return Err("--pkg-version: the folder has a Cargo.toml, its version is the one".into());
    }
    let done = if check {
        crate::module_commands::check(&folder, given)
    } else {
        crate::module_commands::write(&folder, given)
    };
    match done {
        Ok(()) => Ok(0),
        Err(m) => {
            drop(writeln!(out, "error: {m}"));
            Ok(1)
        }
    }
}
