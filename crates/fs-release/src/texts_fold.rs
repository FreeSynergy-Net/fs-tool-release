//! Pattern: Facade (the command line of `texts-fold` in, `fs_texts_pack` behind it; rc 0 folded, rc 1 the texts are not sound or a file cannot
//! be written, rc 2 bad input).
//!
//! Two modes (CUT-text-objects 3.7):
//! * `fs-release texts-fold --sources DIR --out FILE [--common FILE]`: the `en.mf2` / `de.mf2` pairs of a module become ONE file of AS2 text
//!   objects; a text that equals a shared text in every language is named on the way out;
//! * `fs-release texts-fold --form FILE... [--common FILE]`: the `[[message]]` rows of form files become `[[text]]` rows, in place (git keeps
//!   the old file): equal to a shared text `common = "<id>"`, partly equal `common` + `map` + `reason = "TODO"`, else a `map`.

use std::path::{Path, PathBuf};

use clap::Args;
use fs_texts_pack::{fold, fold_form, read_mf2_dir, Common, PackError};

/// Arguments of `texts-fold`.
#[derive(Args, Clone)]
pub struct TextsFoldArgs {
    /// Folder with the `<language>.mf2` sources of one module (text objects that are there already are not read).
    #[arg(long, requires = "out", conflicts_with = "form")]
    sources: Option<PathBuf>,
    /// The file to write for `--sources`, for example `texts/module.as2.json`; refused when it exists (nothing is overwritten silently).
    #[arg(long, requires = "sources")]
    out: Option<PathBuf>,
    /// Form files whose `[[message]]` rows are folded in place.
    #[arg(long, num_args = 1.., conflicts_with = "sources")]
    form: Vec<PathBuf>,
    /// The common set (`common.as2.json`).
    #[arg(long)]
    common: Option<PathBuf>,
}

fn io(path: &Path, e: &std::io::Error) -> PackError {
    PackError::Io(format!("{}: {e}", path.display()))
}

fn objects(sources: &Path, out: &Path, common: &Common) -> Result<(), PackError> {
    let result = fold(&read_mf2_dir(sources)?, common)?;
    if out.exists() {
        return Err(PackError::Io(format!(
            "{}: exists, nothing is overwritten",
            out.display()
        )));
    }
    std::fs::write(out, &result.json).map_err(|e| io(out, &e))?;
    for (id, shared) in &result.same_as_common {
        println!("same as {shared}: {id}");
    }
    println!(
        "GREEN texts-fold: {} written ({} like the common set)",
        out.display(),
        result.same_as_common.len()
    );
    Ok(())
}

fn forms(files: &[PathBuf], common: &Common) -> Result<(), PackError> {
    for file in files {
        let source = std::fs::read_to_string(file).map_err(|e| io(file, &e))?;
        let result = fold_form(&source, common)?;
        if result.rows > 0 {
            std::fs::write(file, &result.toml).map_err(|e| io(file, &e))?;
        }
        println!(
            "{}: {} text rows ({} common, {} to decide)",
            file.display(),
            result.rows,
            result.exact,
            result.partial
        );
    }
    println!("GREEN texts-fold: {} form file(s)", files.len());
    Ok(())
}

fn folded(a: &TextsFoldArgs) -> Result<(), PackError> {
    let common = a
        .common
        .as_deref()
        .map_or_else(|| Ok(Common::default()), Common::read)?;
    match (&a.sources, &a.out) {
        (Some(sources), Some(out)) => objects(sources, out, &common),
        _ if !a.form.is_empty() => forms(&a.form, &common),
        _ => Err(PackError::Io(
            "give `--sources DIR --out FILE` or `--form FILE...`".to_owned(),
        )),
    }
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &TextsFoldArgs) -> i32 {
    match folded(a) {
        Ok(()) => 0,
        Err(e @ PackError::Io(_)) if a.sources.is_none() && a.form.is_empty() => {
            eprintln!("RED texts-fold: {e}");
            2
        }
        Err(e) => {
            eprintln!("RED texts-fold: {e}");
            1
        }
    }
}
