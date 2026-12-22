//! Pattern: Facade (the two commands of the R2 step 1 over the library: write the import data from the old index, and prove it equal).
//!
//! `fs-tool-index-generator import-file <old-index-dir> <commit> <out-dir>`: writes `crate-import.toml` and `crate-yanks.toml` (the first line
//! names the 40-hex commit the old index was read at; a second run on that commit gives byte-equal files).
//! `fs-tool-index-generator verify <old-index-dir> <import-file> <yanks-file>`: rebuilds EVERY imported row from its `.crate` file in
//! `<old-index-dir>/crates/<name>/`, recomputes the sha256 and compares with the old index; exit 0 only when all rows are equal.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fs_tool_index_generator::{
    compare, generate_imports, import_list_from_index, parse_import_file, parse_yanks_file,
    render_import_file, render_yanks_file, yanks_from_index, CrateFiles, Lists,
};

/// Files of the old index repo that are not index files.
const NOT_INDEX: [&str; 6] = [
    "README.md",
    "CHECKLIST.md",
    "LICENSE",
    "allowed-sources.txt",
    ".gitignore",
    ".gitattributes",
];

struct Dir(PathBuf);
impl CrateFiles for Dir {
    fn bytes(&self, name: &str, version: &str) -> Option<Vec<u8>> {
        std::fs::read(
            self.0
                .join("crates")
                .join(name)
                .join(format!("{name}-{version}.crate")),
        )
        .ok()
    }
}

fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        let rel = path
            .strip_prefix(base)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned();
        if path.is_dir() {
            if !matches!(rel.as_str(), ".git" | "crates" | ".github") {
                walk(base, &path, out)?;
            }
        } else if !NOT_INDEX.contains(&rel.as_str()) {
            out.insert(
                rel.clone(),
                std::fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?,
            );
        }
    }
    Ok(())
}

fn index_of(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut index = BTreeMap::new();
    walk(dir, dir, &mut index)?;
    Ok(index)
}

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
    let index = index_of(dir)?;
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

fn verify(dir: &Path, import: &Path, yanks: &Path) -> Result<String, String> {
    let (commit, imports) =
        parse_import_file(&std::fs::read_to_string(import).map_err(|e| e.to_string())?)?;
    let (yanks_commit, yanked) =
        parse_yanks_file(&std::fs::read_to_string(yanks).map_err(|e| e.to_string())?)?;
    if yanks_commit != commit {
        return Err(format!(
            "the yank file names {yanks_commit}, the import file {commit}"
        ));
    }
    tied_to(dir, &commit)?;
    let index = index_of(dir)?;
    let lists = Lists {
        yanks: yanked,
        ..Lists::default()
    };
    let report = generate_imports(&imports, &Dir(dir.to_path_buf()), &lists, &BTreeMap::new());
    let result = compare(&report.files, &index);
    let summary = format!(
        "source {commit}: {} imports, {} refused, {} rows generated, {} in the old index, {} differing, config.json: {}",
        imports.len(),
        report.refused.len(),
        result.rows,
        result.reference_rows,
        result.differing_rows.len(),
        result.config_note.as_deref().unwrap_or("equal")
    );
    if report.refused.is_empty() && result.rows == imports.len() && result.rows_equal() {
        Ok(format!("EQUAL: {summary}"))
    } else {
        Err(format!(
            "NOT EQUAL: {summary}; first problems: {:?} {:?}",
            report.refused.iter().take(3).collect::<Vec<_>>(),
            result.differing_rows.iter().take(3).collect::<Vec<_>>()
        ))
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["import-file", dir, commit, out] => import_file(Path::new(dir), commit, Path::new(out)),
        ["verify", dir, import, yanks] => verify(Path::new(dir), Path::new(import), Path::new(yanks)),
        _ => Err("usage: import-file <old-index-dir> <commit> <out-dir> | verify <old-index-dir> <import-file> <yanks-file>".into()),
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
