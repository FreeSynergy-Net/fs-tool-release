//! Pattern: Facade (the command line of `texts-fold` in, `fs_texts_pack::fold` behind it; rc 0 folded, rc 1 the texts are not sound or the
//! file cannot be written, rc 2 bad input).
//!
//! `fs-release texts-fold --sources DIR --out FILE [--common FILE]`: the `en.mf2` / `de.mf2` pairs of a module become ONE file of AS2 text
//! objects (CUT-text-objects 3.7 step 4). A text that equals a shared text of the common set in every language is named on the way out.

use std::path::PathBuf;

use clap::Args;
use fs_texts_pack::{fold, read_mf2_dir, Common, PackError};

/// Arguments of `texts-fold`.
#[derive(Args, Clone)]
pub struct TextsFoldArgs {
    /// Folder with the `<language>.mf2` sources of one module (text objects that are there already are not read).
    #[arg(long)]
    sources: PathBuf,
    /// The file to write, for example `texts/module.as2.json`; refused when it exists (nothing is overwritten silently).
    #[arg(long)]
    out: PathBuf,
    /// The common set (`common.as2.json`): a text that equals one of its texts in every language is named in the output.
    #[arg(long)]
    common: Option<PathBuf>,
}

fn folded(a: &TextsFoldArgs) -> Result<(), PackError> {
    let common = a
        .common
        .as_deref()
        .map_or_else(|| Ok(Common::default()), Common::read)?;
    let result = fold(&read_mf2_dir(&a.sources)?, &common)?;
    if a.out.exists() {
        return Err(PackError::Io(format!(
            "{}: exists, nothing is overwritten",
            a.out.display()
        )));
    }
    std::fs::write(&a.out, &result.json)
        .map_err(|e| PackError::Io(format!("{}: {e}", a.out.display())))?;
    for (id, shared) in &result.same_as_common {
        println!("same as {shared}: {id}");
    }
    println!(
        "GREEN texts-fold: {} written ({} like the common set)",
        a.out.display(),
        result.same_as_common.len()
    );
    Ok(())
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &TextsFoldArgs) -> i32 {
    match folded(a) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("RED texts-fold: {e}");
            1
        }
    }
}
