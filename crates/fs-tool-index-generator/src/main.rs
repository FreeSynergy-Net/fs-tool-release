//! Pattern: Facade (the command of the R2 step 1 over the library: write the import data from the old index).
//!
//! `fs-tool-index-generator import-file <old-index-dir> <commit> <out-dir>`: writes `crate-import.toml` and `crate-yanks.toml` (the first line
//! names the 40-hex commit the old index was read at; a second run on that commit gives byte-equal files).
//! There is no `verify` command: the equality proof of the registry move is `fs-release index generate` followed by `index compare` (the whole path, with the address data), run every night by `index-nightly`.

use std::path::Path;
use std::process::ExitCode;

use fs_tool_index_generator::{
    import_list_from_index, read_index_dir, render_import_file, render_yanks_file, yanks_from_index,
};

/// The checkout must be the commit the data names, and clean: otherwise the proof would be about something else.
fn tied_to(dir: &Path, commit: &str) -> Result<(), String> {
    let git = |args: &[&str]| -> Result<String, String> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            Err(format!("git {args:?} failed in {}", dir.display()))
        }
    };
    let head = git(&["rev-parse", "HEAD"])?;
    if head != commit {
        return Err(format!(
            "the checkout is at {head}, the data names {commit}"
        ));
    }
    if !git(&["status", "--porcelain"])?.is_empty() {
        return Err("the checkout has uncommitted changes".into());
    }
    Ok(())
}

fn import_file(dir: &Path, commit: &str, out: &Path) -> Result<String, String> {
    if commit.len() != 40 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("the commit must be 40 hex digits".into());
    }
    tied_to(dir, commit)?;
    let index = read_index_dir(dir)?;
    let rows = import_list_from_index(&index)?;
    let yanks = yanks_from_index(&index, commit)?;
    std::fs::write(
        out.join("crate-import.toml"),
        render_import_file(commit, &rows)?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("crate-yanks.toml"),
        render_yanks_file(commit, &yanks)?,
    )
    .map_err(|e| e.to_string())?;
    Ok(format!(
        "{} imports, {} yanks, source commit {commit}",
        rows.len(),
        yanks.len()
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["import-file", dir, commit, out] => import_file(Path::new(dir), commit, Path::new(out)),
        _ => Err("usage: import-file <old-index-dir> <commit> <out-dir>".into()),
    };
    match result {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(text) => {
            eprintln!("{text}");
            ExitCode::FAILURE
        }
    }
}
