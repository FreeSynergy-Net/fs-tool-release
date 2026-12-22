//! Pattern: Facade (`fs-release check-program-code [dir] --repo-id N --repo NAME [--list FILE] [--list-ratchet]`: the gate "a program repo holds no code" over a checkout, one line per finding; rc 0 clean or within the list, rc 1 a finding, rc 2 bad input).
//!
//! The mode is not an input: a repo that is not in the list is blocked at once, a listed one is held to its numbers. The rule itself is `fs-program-rule`
//! (the same predicate as `fs-blueprint check`, rule `code-in-program`); no `[[exception]]` is read here, because none counts (CLAUDE.md section 12).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args;
use fs_program_rule::is_bare_program_name;

use super::families::{ratchet as families_ratchet, Families};
use super::kinds::Kinds;
use super::legacy::List;
use super::model::{Finding, Level, Signal};
use super::scan::scan;
use fs_gate::ratchet::Ratchet;

/// Where the list lies in the checkout of fs-release (for the ratchet against `origin/main`).
const LIST_PATH: &str = "data/program-code-legacy.toml";
/// The family words (the ONE closed list of name families; a new word needs the advisors' row).
const FAMILIES_PATH: &str = "data/name-families.toml";

/// The gate `program-code`: no Rust source, no Cargo file and no Rust text in a program repo; the old stock is held by a list that may only shrink.
#[derive(Args, Clone)]
pub struct ProgramCodeArgs {
    /// The checkout to scan (with `--list-ratchet`: a checkout of fs-release).
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// GitHub `repository_id` of the repo (context `github.repository_id`; the key of the list, stays when the repo is renamed).
    #[arg(long)]
    repo_id: Option<u64>,
    /// Name of the repo (`NAME` or `OWNER/NAME`), for the name signal and the output.
    #[arg(long)]
    repo: Option<String>,
    /// The list file (default: the list embedded in this fs-release revision, never one of the caller).
    #[arg(long)]
    list: Option<PathBuf>,
    /// Compare the list with the one of `origin/main` (or `--baseline`): an entry may only shrink or vanish; rc 1 when it grew.
    #[arg(long)]
    list_ratchet: bool,
    /// The list to compare with, instead of `git show origin/main:data/program-code-legacy.toml` in `dir`.
    #[arg(long, hide = true)]
    baseline: Option<PathBuf>,
    /// The family-word list to check with `--list-ratchet` (default: `data/name-families.toml` of `dir`).
    #[arg(long, hide = true)]
    families: Option<PathBuf>,
    /// The family-word list to compare with (default: the one of `origin/main`).
    #[arg(long, hide = true)]
    families_baseline: Option<PathBuf>,
}

/// The result of one check: the findings, the signals that make the repo a program, and the closing line.
#[must_use]
pub fn check(
    dir: &Path,
    repo_id: u64,
    repo: &str,
    list: &List,
) -> (Vec<Finding>, Vec<Signal>, String) {
    let signals = signals_of(dir, repo_id, repo, list);
    if signals.is_empty() && is_data_repo(repo) {
        return data_repo(dir, repo);
    }
    if signals.is_empty() {
        let line = format!("program-code: {repo} not a program (no scaffold.toml [program], not listed, name is no bare fs-<x>)");
        return (Vec::new(), signals, line);
    }
    let counts = scan(dir, &Kinds::embedded());
    let mut out: Vec<Finding> = Vec::new();
    if !counts.unknown.is_empty() {
        let shown: Vec<&str> = counts.unknown.iter().take(30).map(String::as_str).collect();
        out.push(Finding::warn(
            "(repo)",
            format!(
                "file-unknown (a hint, not red): {} file(s) are neither a known kind of data nor code: {}{}",
                counts.unknown.len(),
                shown.join(", "),
                if counts.unknown.len() > shown.len() { ", ..." } else { "" }
            ),
        ));
    }
    out.extend(
        counts
            .unreadable
            .iter()
            .map(|f| Finding::error(f, "cannot be read (never green)")),
    );
    let Some(e) = list.legacy_of(repo_id) else {
        for (f, why) in &counts.forbidden {
            out.push(Finding::red(f, why.reason()));
        }
        let line = if counts.forbidden.is_empty() {
            format!("program-code: {repo} clean")
        } else {
            format!(
                "program-code: {repo} not listed: {} forbidden file(s), {} line(s) of source",
                counts.forbidden.len(),
                counts.lines
            )
        };
        return (out, signals, line);
    };
    let (files, lines) = (counts.files(), counts.lines);
    if files > e.max_files {
        out.push(Finding::red(
            "(repo)",
            format!("{files} source files, the list allows {}", e.max_files),
        ));
    }
    if lines > e.max_lines {
        out.push(Finding::red(
            "(repo)",
            format!("{lines} lines of source, the list allows {}", e.max_lines),
        ));
    }
    // with only uncounted files left the entry still holds them, so it stays
    let line = if counts.forbidden.is_empty() {
        out.push(Finding::warn(
            "(repo)",
            "no code left: the list entry can be removed",
        ));
        format!("program-code: {repo} clean")
    } else {
        format!(
            "program-code: {repo} legacy files {files}/{} lines {lines}/{}",
            e.max_files, e.max_lines
        )
    };
    (out, signals, line)
}

/// Whether the repo is a data repo: the family prefix `fs-data-` WITH the hyphen (the bare program `fs-data` is none and stays under the program gate).
fn is_data_repo(repo: &str) -> bool {
    repo.rsplit('/')
        .next()
        .is_some_and(|n| n.starts_with("fs-data-"))
}

/// A data repo (family word `data-`, rows of Advisor1 and Advisor4 22.12.2026) is no program but gets a STRICTER gate: no code of any kind (no `.rs`, no Cargo, no script, no executable)
/// and nothing unknown: only data files, licence and notice texts and CI callers. Every finding is red.
fn data_repo(dir: &Path, repo: &str) -> (Vec<Finding>, Vec<Signal>, String) {
    let kinds = Kinds::embedded();
    let counts = scan(dir, &kinds);
    let mut out: Vec<Finding> = Vec::new();
    out.extend(
        counts
            .unreadable
            .iter()
            .map(|f| Finding::error(f, "cannot be read (never green)")),
    );
    for (f, why) in &counts.forbidden {
        out.push(Finding::red(f, why.reason()));
    }
    for f in counts.unknown.iter().filter(|f| !kinds.is_data_file(f)) {
        out.push(Finding::red(
            f,
            "a data repo holds only data files, licence and notice texts and CI callers: this file is none of them",
        ));
    }
    let line = if out.is_empty() {
        format!("program-code: {repo} data repo clean (family `data-`: no code, only data)")
    } else {
        format!(
            "program-code: {repo} data repo: {} file(s) a data repo may not hold",
            out.len()
        )
    };
    (out, Vec::new(), line)
}

fn signals_of(dir: &Path, repo_id: u64, repo: &str, list: &List) -> Vec<Signal> {
    let mut s = Vec::new();
    if let Ok(text) = fs::read_to_string(dir.join("scaffold.toml")) {
        let program =
            toml::from_str::<toml::Table>(&text).map_or(true, |t| t.contains_key("program"));
        if program {
            s.push(Signal::Scaffold);
        }
    } else if dir.join("scaffold.toml").exists() {
        s.push(Signal::Scaffold);
    }
    if list.legacy_of(repo_id).is_some() {
        s.push(Signal::Listed);
    }
    let mut prefixes = list.prefixes.clone();
    prefixes.extend(Families::embedded().words());
    if is_bare_program_name(repo, &prefixes, &list.names) && !list.is_library(repo_id, repo) {
        s.push(Signal::BareName);
    }
    s
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &ProgramCodeArgs) -> i32 {
    match go(a) {
        Ok(rc) => rc,
        Err(e) => {
            eprintln!("fs-release check-program-code: {e}");
            2
        }
    }
}

fn go(a: &ProgramCodeArgs) -> Result<i32, String> {
    if !a.dir.is_dir() {
        return Err(format!("{} is not a directory", a.dir.display()));
    }
    let list = List::load(a.list.as_deref())?;
    if a.list_ratchet {
        return ratchet_run(a, &list);
    }
    let (Some(id), Some(repo)) = (a.repo_id, a.repo.as_deref()) else {
        return Err("--repo-id and --repo are required".into());
    };
    let (findings, signals, line) = check(&a.dir, id, repo, &list);
    if !signals.is_empty() {
        let names: Vec<&str> = signals.iter().map(Signal::name).collect();
        println!(
            "program-code: {repo} is a program (signal: {})",
            names.join(", ")
        );
    }
    for f in &findings {
        let tag = match f.level {
            Level::Red => "red",
            Level::Warn => "warn",
            Level::Error => "error",
        };
        println!("{tag}: [program-code] {}: {}", f.file, f.message);
    }
    println!("{line}");
    if findings.iter().any(|f| f.level == Level::Error) {
        return Ok(2);
    }
    Ok(i32::from(findings.iter().any(|f| f.level == Level::Red)))
}

fn ratchet_run(a: &ProgramCodeArgs, new: &List) -> Result<i32, String> {
    let base_text = if let Some(p) = &a.baseline {
        fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?
    } else if let Some(t) = git_show(&a.dir, LIST_PATH)? {
        t
    } else {
        println!("program-code: ratchet: no {LIST_PATH} on origin/main yet, first list");
        return Ok(0);
    };
    let base = List::parse(&base_text).map_err(|e| format!("baseline: {e}"))?;
    let mut rows: Vec<String> = new.loosened_since(&base).into_iter().map(|r| r.0).collect();
    let fam_new = match &a.families {
        Some(p) => {
            Families::parse(&fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?)?
        }
        None => {
            Families::parse(&fs::read_to_string(a.dir.join(FAMILIES_PATH)).unwrap_or_default())?
        }
    };
    let fam_base_text = match &a.families_baseline {
        Some(p) => Some(fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?),
        None if a.baseline.is_some() => Some(String::new()),
        None => git_show(&a.dir, FAMILIES_PATH)?,
    };
    let fam_base = match fam_base_text {
        Some(t) => Families::parse(&t).map_err(|e| format!("family baseline: {e}"))?,
        None => Families::default(),
    };
    rows.extend(families_ratchet(&fam_base, &fam_new, new));
    for r in &rows {
        println!("red: [program-code-ratchet] {r}");
    }
    println!("program-code: ratchet {} finding(s)", rows.len());
    Ok(i32::from(!rows.is_empty()))
}

/// The list file `path` on `origin/main`; `None` when the file is not there (a first list), an error when git cannot answer at all.
pub(crate) fn git_show(dir: &Path, path: &str) -> Result<Option<String>, String> {
    let have_main = Command::new("git")
        .args(["rev-parse", "--verify", "-q", "origin/main^{commit}"])
        .current_dir(dir)
        .output()
        .map_err(|e| format!("git: {e}"))?
        .status
        .success();
    if !have_main {
        return Err("origin/main not found (fetch it, never skip)".into());
    }
    // "is the file on origin/main?" is asked with ls-tree (locale independent); only "not there" is a first list, every other failure is rc 2, never green
    let ls = Command::new("git")
        .args(["ls-tree", "--name-only", "origin/main", "--", path])
        .current_dir(dir)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !ls.status.success() {
        return Err(format!(
            "git ls-tree origin/main failed: {}",
            String::from_utf8_lossy(&ls.stderr).trim()
        ));
    }
    if ls.stdout.iter().all(u8::is_ascii_whitespace) {
        return Ok(None);
    }
    let o = Command::new("git")
        .args(["show", &format!("origin/main:{path}")])
        .current_dir(dir)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if o.status.success() {
        Ok(Some(String::from_utf8_lossy(&o.stdout).into_owned()))
    } else {
        Err(format!(
            "git show origin/main:{path} failed: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        ))
    }
}
