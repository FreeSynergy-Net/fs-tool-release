//! Pattern: Specification (command of the gate `crate-names`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

use super::data::{parse, render, Data, Entry, BASELINE_FILE};
use super::scan::{is_program, manifests};

const BASELINE_PATH: &str = "data/crate-names-baseline.tsv";

#[derive(Args, Debug)]
pub struct CrateNamesArgs {
    /// The checkout to scan.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// The repo name of the checkout (default: `GITHUB_REPOSITORY` without the owner, else the folder name).
    #[arg(long)]
    repo: Option<String>,
    /// Directory of the data files (default: `<dir>/data`).
    #[arg(long)]
    data: Option<PathBuf>,
    /// Replace the baseline lines of this repo with the breaks found now (the documented way to take the stock; afterwards it may only shrink).
    #[arg(long)]
    write_baseline: bool,
    /// The baseline may only shrink compared with the one of `origin/main` (`git show` in `dir`); rc 1 when it grew.
    #[arg(long)]
    list_ratchet: bool,
}

/// The breaks found now, and the findings against the baseline of this repo.
#[derive(Debug, Default)]
pub struct Report {
    pub current: BTreeSet<Entry>,
    pub findings: Vec<String>,
}

/// Scan `root` as the repo `repo`: the breaks of the two rules and the comparison with the baseline.
///
/// # Errors
/// A manifest or a data file cannot be read.
pub fn check(root: &Path, repo: &str, data: &Data) -> Result<Report, String> {
    let program = is_program(root);
    let frozen = data.frozen.contains(repo);
    let mut current = BTreeSet::new();
    for m in manifests(root)? {
        // a pointer crate is an OLD name that depends on its NEW name (the generated crate); an old name that does not is just not renamed yet
        let pointer = m
            .package
            .as_ref()
            .and_then(|p| data.retired.get(p))
            .is_some_and(|new| m.deps.contains(new));
        if let Some(p) = m.package.as_ref().filter(|_| !program && !pointer) {
            if !data.exempt.contains(p) && !data.keywords.iter().any(|k| p.starts_with(k.as_str()))
            {
                current.insert(entry("keyword", repo, p.clone()));
            }
        }
        if frozen || pointer {
            continue;
        }
        for d in m.deps.iter().filter(|d| data.retired.contains_key(*d)) {
            current.insert(entry("old-use", repo, format!("{} {d}", m.rel)));
        }
    }
    let base: BTreeSet<Entry> = parse(&data.baseline_text)?
        .into_iter()
        .filter(|e| e.repo == repo)
        .collect();
    let mut findings = Vec::new();
    for e in current.difference(&base) {
        findings.push(match e.kind.as_str() {
            "keyword" => format!("red: [crate-names] `{}` has no keyword of data/crate-names.toml and `{repo}` is not a program repo (a bare fs-<name> is only for a program)", e.name),
            _ => format!("red: [crate-names] new use of an old crate name ({}): it is `{}` now, see data/retired-crate-names.tsv", e.name, new_name(data, &e.name)),
        });
    }
    for e in base.difference(&current) {
        findings.push(format!("red: [crate-names] stale baseline line ({}) `{}` of `{repo}`: it is fixed, remove the line (the list only shrinks)", e.kind, e.name));
    }
    Ok(Report { current, findings })
}

fn entry(kind: &str, repo: &str, name: String) -> Entry {
    Entry {
        kind: kind.into(),
        repo: repo.into(),
        name,
    }
}

fn new_name<'a>(data: &'a Data, name: &str) -> &'a str {
    let old = name.rsplit(' ').next().unwrap_or(name);
    data.retired.get(old).map_or("?", String::as_str)
}

#[must_use]
pub fn run(a: &CrateNamesArgs) -> i32 {
    match go(a) {
        Ok(rc) => rc,
        Err(e) => {
            eprintln!("fs-ci check-crate-names: {e}");
            2
        }
    }
}

fn repo_name(a: &CrateNamesArgs) -> String {
    a.repo
        .clone()
        .or_else(|| {
            std::env::var("GITHUB_REPOSITORY")
                .ok()
                .map(|r| r.rsplit('/').next().unwrap_or_default().to_string())
        })
        .filter(|r| !r.is_empty())
        .or_else(|| {
            fs::canonicalize(&a.dir)
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        })
        .unwrap_or_default()
}

fn go(a: &CrateNamesArgs) -> Result<i32, String> {
    if !a.dir.is_dir() {
        return Err(format!("{} is not a directory", a.dir.display()));
    }
    let dir = a.data.clone().unwrap_or_else(|| a.dir.join("data"));
    let data = Data::load(&dir)?;
    if a.list_ratchet {
        return ratchet(&a.dir, &data.baseline_text);
    }
    let repo = repo_name(a);
    let report = check(&a.dir, &repo, &data)?;
    if a.write_baseline {
        let mut all: BTreeSet<Entry> = parse(&data.baseline_text)?
            .into_iter()
            .filter(|e| e.repo != repo)
            .collect();
        all.extend(report.current.iter().cloned());
        let path = dir.join(BASELINE_FILE);
        fs::write(&path, render(&all)).map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "crate-names: {repo}: {} lines in the baseline ({} lines in all)",
            report.current.len(),
            all.len()
        );
        return Ok(0);
    }
    for f in &report.findings {
        println!("{f}");
    }
    println!(
        "crate-names: {repo}: {} breaks in the baseline stock, {} findings",
        report.current.len(),
        report.findings.len()
    );
    Ok(i32::from(!report.findings.is_empty()))
}

fn ratchet(dir: &Path, now: &str) -> Result<i32, String> {
    let Some(old_text) = crate::program_code::git_show(dir, BASELINE_PATH)? else {
        println!("crate-names: no baseline on origin/main yet, nothing to compare");
        return Ok(0);
    };
    let red = compare_lists(&old_text, now)?;
    for l in &red {
        println!("{l}");
    }
    Ok(i32::from(!red.is_empty()))
}

/// Red lines for every baseline line of `now` that origin/main does not hold (pure, so a test runs it without git).
///
/// A `keyword` line must be there exactly. An `old-use` line (`<manifest> <old crate>`) follows its manifest: when a manifest MOVES (a crate cut moves
/// `crates/a/Cargo.toml` to `crates/b/Cargo.toml`) the same use of the same old crate in the same repo is the SAME break in a new place. So the
/// number of `old-use` lines per (repo, old crate) may not grow; the path does not count. A second manifest that newly uses the old crate raises the count and is red.
/// KNOWN LIMIT (a SWAP): manifest A drops an old crate while manifest B newly takes it, in one head that also re-paths the baseline line: the count stays equal, so the
/// ratchet and the full gate both pass. The row `a_swap_between_two_manifests_passes_the_ratchet` shows it, so nobody believes it is covered.
///
/// # Errors
/// A line of either text is not three columns.
pub fn compare_lists(old_text: &str, now: &str) -> Result<Vec<String>, String> {
    let old = parse(old_text)?;
    let exact: BTreeSet<&Entry> = old.iter().filter(|e| e.kind != OLD_USE).collect();
    let mut allowed: BTreeMap<(String, String), usize> = BTreeMap::new();
    for e in old.iter().filter(|e| e.kind == OLD_USE) {
        *allowed.entry(old_use_key(e)).or_default() += 1;
    }
    let mut red = Vec::new();
    for e in parse(now)? {
        let known = if e.kind == OLD_USE {
            match allowed.get_mut(&old_use_key(&e)) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    true
                }
                _ => false,
            }
        } else {
            exact.contains(&e)
        };
        if !known {
            red.push(format!(
                "red: [crate-names] baseline grew: ({}) `{}` of `{}` is not on origin/main",
                e.kind, e.name, e.repo
            ));
        }
    }
    Ok(red)
}

/// The kind word of a baseline line that names a use of an old crate name.
const OLD_USE: &str = "old-use";

/// (repo, old crate) of an `old-use` line: the name is `<manifest> <old crate>`, the path is dropped.
fn old_use_key(e: &Entry) -> (String, String) {
    let crate_name = e.name.rsplit(' ').next().unwrap_or("").to_string();
    (e.repo.clone(), crate_name)
}
