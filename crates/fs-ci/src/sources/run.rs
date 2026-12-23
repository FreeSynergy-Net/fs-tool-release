//! Pattern: Facade (`fs-release check-sources [dir] [--kind library|program] [--mode off|warn|block]`: the four source gates over a checkout, one output line per finding; rc 0 clean or `warn`/`off`, rc 1 a finding with `block`, rc 2 bad input).
//!
//! Default mode is `warn`: the gates are not sharp yet (only a repo that took its own crates from the registry can pass), so no program turns red because of them. `scripts/check_lock_sources.py` stays as it is.

use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

use super::lock::check_lock;
use super::manifest::{check_config, check_manifest};
use super::model::{Finding, Kind, Mode};
use super::own::Own;
use super::publish::check_publish;

/// The source gates of a checkout: one version and one source per own crate (registry `freesynergy`), no git dependency on an own repo in a library, no committed patch onto a neighbour.
#[derive(Args, Clone)]
pub struct SourcesArgs {
    /// The checkout to scan.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// `library` (git dependencies on own repos are checked) or `program` (an end product with a lock).
    #[arg(long, default_value = "library")]
    kind: String,
    /// `off` (nothing), `warn` (print, rc 0) or `block` (a finding is rc 1).
    #[arg(long, default_value = "warn")]
    mode: String,
    /// `allowed-sources.txt` of the registry repo `fs-crates`: its packages are the own crates (without it no crate is own by name; an own git URL or the registry as source still counts).
    #[arg(long)]
    allow: Option<PathBuf>,
}

/// All findings of the three gates in `dir` (the lock only when `Cargo.lock` is at the root).
#[must_use]
pub fn check(dir: &Path, kind: Kind, own: &Own) -> Vec<Finding> {
    let mut out = Vec::new();
    let lock = dir.join("Cargo.lock");
    if lock.is_file() {
        out.extend(check_lock(&lock, "Cargo.lock", own));
    }
    let mut files = Vec::new();
    walk(dir, dir, &mut files);
    files.sort();
    for rel in files {
        let Ok(text) = fs::read_to_string(dir.join(&rel)) else {
            continue;
        };
        if rel.file_name().is_some_and(|n| n == "Cargo.toml") {
            out.extend(check_manifest(&text, &rel, kind, own));
        } else {
            out.extend(check_config(&text, &rel, own));
        }
    }
    out
}

/// `Cargo.toml` files and `.cargo/config(.toml)` files below `dir` (never `target`, `.git`).
fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if name != "target" && name != ".git" {
                walk(root, &p, out);
            }
        } else if let Ok(rel) = p.strip_prefix(root) {
            let in_cargo = rel
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|n| n == ".cargo");
            if name == "Cargo.toml" || (in_cargo && (name == "config" || name == "config.toml")) {
                out.push(rel.to_path_buf());
            }
        }
    }
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &SourcesArgs) -> i32 {
    let (Some(kind), Some(mode)) = (Kind::parse(&a.kind), Mode::parse(&a.mode)) else {
        eprintln!("fs-release check-sources: --kind library|program, --mode off|warn|block");
        return 2;
    };
    if !a.dir.is_dir() {
        eprintln!(
            "fs-release check-sources: {} is not a directory",
            a.dir.display()
        );
        return 2;
    }
    if mode == Mode::Off {
        return 0;
    }
    let own = match own_of(a.allow.as_deref()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("fs-release check-sources: {e}");
            return 2;
        }
    };
    let mut findings = check(&a.dir, kind, &own);
    if kind == Kind::Library {
        findings.extend(check_publish(&a.dir));
    }
    let tag = if mode == Mode::Block { "red" } else { "warn" };
    for f in &findings {
        println!("{tag}: [{}] {}: {}", f.gate.name(), f.file, f.message);
    }
    println!(
        "check-sources: {} finding(s), mode {}",
        findings.len(),
        a.mode
    );
    i32::from(mode == Mode::Block && !findings.is_empty())
}

/// The own crates from the allow list file (none without a file).
fn own_of(allow: Option<&Path>) -> Result<Own, String> {
    let Some(p) = allow else {
        return Ok(Own::none());
    };
    let text = fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Own::from_allow_list(&text).map_err(|e| format!("{}: {e}", p.display()))
}
