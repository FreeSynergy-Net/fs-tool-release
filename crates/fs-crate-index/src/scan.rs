//! Pattern: Pipeline (pull path, ADR 0093): `scan` = job 1 (reads, packages, checks, writes a plan), `apply` = job 2 (only enters; the tool comes from its own job and is checked by sha256).
//!
//! The allow list lives in the registry repo itself (`allowed-sources.txt`): one line per source repo, `owner/repo <first-version> <package>...`, the
//! packages in dependency order (a package may depend on the ones before it). A change of that file needs a review (CODEOWNERS, docs/crate-index.md).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};
use semver::Version;

use crate::allow::{list_tags, parse_allow, url_of, TagInfo};
use crate::plan::{fold, RepoPlan};
use crate::publish::{git_out, lock_tracked, package};
use crate::semver::{gate, work_for, Outcome, SemverArgs};

/// The arguments of `scan`.
#[derive(clap::Args, Clone)]
pub struct ScanArgs {
    /// Allow list (`allowed-sources.txt` of the registry repo).
    #[arg(long)]
    pub allow: PathBuf,
    /// Checkout of the registry repo (read only here).
    #[arg(long)]
    pub registry_dir: PathBuf,
    /// Base URL of the source repos.
    #[arg(long, default_value = "https://github.com")]
    pub source_base: String,
    /// New, empty directory for the clones and the packaging output.
    #[arg(long)]
    pub work_dir: PathBuf,
    /// New, empty directory for the result: `plan.txt` and the `.crate` files (the hand-over to `apply`).
    #[arg(long)]
    pub out: PathBuf,
    /// `cargo-semver-checks` binary (pinned, checksum checked by the workflow). REQUIRED (r3, M2): without it a crate with a baseline cannot be checked, and then nothing is planned (RED).
    #[arg(long, required = true)]
    pub semver_checks: Option<PathBuf>,
    /// `fs-release` binary for the source gates (`check-sources --kind library --mode block --allow <allow list>`). REQUIRED for a source repo WITHOUT a tracked `Cargo.lock` (a library, decision 8e): `cargo package` then runs without `--locked`, so the supply-chain rule must be checked here; without the binary such a tag is RED, never unchecked.
    #[arg(long)]
    pub sources_gate: Option<PathBuf>,
    /// Name of the CI workflow of the source repos that must be green at the exact tag commit (`check`). REQUIRED: without it nothing is planned (RED), never "not checked = green".
    #[arg(long, required = true)]
    pub ci_gate: Option<String>,
    /// Program that reads the runs (`<cmd> api repos/<repo>/actions/runs?...`, `GH_TOKEN` in the environment).
    #[arg(long, default_value = "gh")]
    pub ci_cmd: String,
}

/// Result of a scan: how many crates are in the plan and the first problem (the scan stops there; earlier tags stay in the plan).
#[derive(Debug)]
pub struct ScanReport {
    pub entries: usize,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

fn in_index(reg: &Path, name: &str, version: &Version) -> Result<bool> {
    Ok(!reg_index::list(reg, name, Some(&format!("={version}")))?.is_empty())
}

/// The commit a tag had when it was entered (from the commit messages of the registry), if any.
fn recorded_commit(reg: &Path, repo: &str, tag: &str) -> Result<Option<String>> {
    let log = git_out(reg, &["log", "--format=%B"])?;
    let key = format!("source: {repo} {tag} commit ");
    Ok(log
        .lines()
        .find_map(|l| l.strip_prefix(&key))
        .map(|r| r.split_whitespace().next().unwrap_or("").to_string()))
}

/// Job 1: finds new tags of the allowed repos, checks them, packages them, writes `plan.txt` and the `.crate` files. Nothing is written to the registry.
///
/// # Errors
/// Only for unusable arguments; a problem with a tag is reported in `ScanReport::error` (and the scan stops there).
pub fn scan(a: &ScanArgs) -> Result<ScanReport> {
    let sources = parse_allow(&std::fs::read_to_string(&a.allow).context("allow list")?)?;
    for d in [&a.work_dir, &a.out] {
        ensure!(
            !d.exists() || d.read_dir()?.next().is_none(),
            "{} must be new or empty",
            d.display()
        );
        std::fs::create_dir_all(d)?;
    }
    let mut report = ScanReport {
        entries: 0,
        notes: Vec::new(),
        error: None,
    };
    let mut plan = String::new();
    'all: for s in &fold(&sources) {
        let tags = match list_tags(&url_of(&a.source_base, &s.repo)) {
            Ok(t) => t,
            Err(e) => {
                report.error = Some(format!("{e:#}"));
                break;
            }
        };
        // a line without any tag from its start version on was not checked: said, not "0 planned" in green
        for from in &s.froms {
            if !tags.iter().any(|t| &t.version >= from) {
                report
                    .notes
                    .push(format!("NOT CHECKED: {} {from}: kein Tag", s.repo));
            }
        }
        let first = s.first();
        for t in tags
            .iter()
            .filter(|t| first.is_some_and(|f| &t.version >= f))
        {
            match scan_tag(a, s, t, &mut plan, &mut report) {
                Ok(()) => {}
                Err(e) => {
                    report.error = Some(format!("{} {}: {e:#}", s.repo, t.name));
                    break 'all;
                }
            }
        }
    }
    std::fs::write(a.out.join("plan.txt"), plan)?;
    // `reg-index` leaves a lock file when it reads: the registry checkout stays as it was
    let _ = std::fs::remove_file(a.registry_dir.join(".cargo-index-lock"));
    Ok(report)
}

/// The source gates for a checkout without a tracked lock (the lock would otherwise carry the rule): `fs-release check-sources` in block mode; no binary or a finding is an error.
fn source_gate(a: &ScanArgs, dir: &Path) -> Result<()> {
    let Some(bin) = &a.sources_gate else {
        bail!("no Cargo.lock is tracked (a library), so cargo package runs without --locked, and no --sources-gate binary was given: the source gates must run, not run is never green");
    };
    let out = std::process::Command::new(bin)
        .args(["check-sources"])
        .arg(dir)
        .args(["--kind", "library", "--mode", "block", "--allow"])
        .arg(&a.allow)
        .output()
        .context("cannot start the source gate")?;
    ensure!(
        out.status.success(),
        "source gates red (no tracked Cargo.lock, so they carry the supply-chain rule):\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    Ok(())
}

/// A version of `pkg` already in the plan of this run for which `new` is NOT a breaking step.
fn planned_compatible(plan: &str, pkg: &str, new: &Version) -> Option<Version> {
    plan.lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|c| c.get(4) == Some(&pkg))
        .filter_map(|c| c.get(5)?.parse::<Version>().ok())
        .find(|v| !crate::step::may_break(std::slice::from_ref(v), new))
}

fn scan_tag(
    a: &ScanArgs,
    s: &RepoPlan,
    t: &TagInfo,
    plan: &mut String,
    rep: &mut ScanReport,
) -> Result<()> {
    let commit = unmoved_commit(&a.registry_dir, &s.repo, t)?;
    let wanted = s.packages_at(&t.version);
    let pending = pending_packages(&a.registry_dir, &wanted, &t.version)?;
    if pending.is_empty() || !ci_green(a, &s.repo, t, commit, rep)? {
        return Ok(());
    }
    let dir = checkout_tag(a, &s.repo, t, commit)?;
    if !lock_tracked(&dir) {
        source_gate(a, &dir)?;
    }
    let files = package(
        &dir,
        &wanted,
        &t.version.to_string(),
        &a.work_dir.join(format!(
            "target-{}",
            dir.file_name().unwrap().to_string_lossy()
        )),
    )?;
    for (p, f) in wanted.iter().zip(&files) {
        if !pending.contains(p) {
            continue;
        }
        let o = semver_outcome(a, &dir, p, &t.version)?;
        if let Some(note) = deferred_note(&o, plan, p, &t.version) {
            rep.notes.push(note);
            continue;
        }
        rep.notes.push(o.line(p));
        enter_plan(a, s, t, commit, p, f, plan)?;
        rep.entries += 1;
    }
    Ok(())
}

/// The commit of an annotated tag that was not moved since it was entered.
fn unmoved_commit<'t>(reg: &Path, repo: &str, t: &'t TagInfo) -> Result<&'t String> {
    let Some(commit) = &t.commit else {
        bail!("the tag is not annotated (lightweight): releases are annotated tags");
    };
    if let Some(old) = recorded_commit(reg, repo, &t.name)? {
        ensure!(
            &old == commit,
            "the tag was MOVED: entered at commit {old}, now at {commit}; nothing is entered again"
        );
    }
    Ok(commit)
}

/// The packages of `wanted` whose `version` is not in the index yet.
fn pending_packages(reg: &Path, wanted: &[String], version: &Version) -> Result<Vec<String>> {
    let mut pending = Vec::new();
    for p in wanted {
        if !in_index(reg, p, version)? {
            pending.push(p.clone());
        }
    }
    Ok(pending)
}

/// The CI gate at the tag commit, noted in the report. A tag that is not green is LEFT OUT (named with run numbers), the scan goes on; nothing is cloned for it.
fn ci_green(
    a: &ScanArgs,
    repo: &str,
    t: &TagInfo,
    commit: &str,
    rep: &mut ScanReport,
) -> Result<bool> {
    let Some(wf) = &a.ci_gate else {
        bail!("no --ci-gate given: the CI gate at the tag commit must be checked, not checked is never green");
    };
    match crate::ci::check(&a.ci_cmd, repo, commit, wf, &t.name)? {
        Ok(ids) => {
            rep.notes.push(format!(
                "CI green: {repo} {} commit {commit}: {wf} runs {}",
                t.name,
                ids.iter().map(u64::to_string).collect::<Vec<_>>().join(" ")
            ));
            Ok(true)
        }
        Err(why) => {
            rep.notes.push(format!(
                "SKIPPED (CI not green): {repo} {} commit {commit}: {why}",
                t.name
            ));
            Ok(false)
        }
    }
}

/// Clones the source repo into the work directory and checks out the tag commit, which must be on main.
fn checkout_tag(a: &ScanArgs, repo: &str, t: &TagInfo, commit: &str) -> Result<PathBuf> {
    let dir = a
        .work_dir
        .join(format!("{}-{}", repo.replace('/', "_"), t.name));
    git_out(
        Path::new("."),
        &[
            "clone",
            "-q",
            &url_of(&a.source_base, repo),
            &dir.to_string_lossy(),
        ],
    )?;
    ensure!(
        git_out(&dir, &["rev-parse", &format!("refs/tags/{}", t.name)])?.trim() == t.tag_object,
        "the tag changed while it was being read"
    );
    git_out(
        &dir,
        &["merge-base", "--is-ancestor", commit, "origin/main"],
    )
    .context("the tag commit is not on main of the source repo")?;
    git_out(&dir, &["checkout", "-q", "--detach", commit])?;
    Ok(dir)
}

/// The semver gate for one package of the checkout; a gate that did not run is an error.
fn semver_outcome(a: &ScanArgs, dir: &Path, p: &str, version: &Version) -> Result<Outcome> {
    let o = gate(&SemverArgs {
        registry: a.registry_dir.to_string_lossy().into_owned(),
        package: p.to_string(),
        source: dir.to_path_buf(),
        version: Some(version.clone()),
        semver_checks: a.semver_checks.clone(),
        work_dir: work_for(&a.work_dir, &format!("{p}-{version}")),
    })?;
    ensure!(
        !matches!(o, Outcome::NotRun(_)),
        "semver gate NOT RUN for {p} (baseline exists, no --semver-checks): not planned, NOT RUN is never green"
    );
    Ok(o)
}

/// The note for a breaking step whose real predecessor is not in the index yet (the next run compares with it).
fn deferred_note(o: &Outcome, plan: &str, p: &str, version: &Version) -> Option<String> {
    if !matches!(o, Outcome::BreakingStep(..)) {
        return None;
    }
    let first = planned_compatible(plan, p, version)?;
    Some(format!(
        "DEFERRED: {p} {version}: {first} is planned in this run and compatible with it; checked in the next run against {first}"
    ))
}

/// Hands one `.crate` file over to `apply`: copies it to the output and writes its plan line.
fn enter_plan(
    a: &ScanArgs,
    s: &RepoPlan,
    t: &TagInfo,
    commit: &str,
    pkg: &str,
    file: &Path,
    plan: &mut String,
) -> Result<()> {
    let fname = file.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::copy(file, a.out.join(&fname))?;
    let _ = writeln!(
        plan,
        "{}\t{}\t{}\t{commit}\t{pkg}\t{}\t{fname}",
        s.repo, t.name, t.tag_object, t.version
    );
    Ok(())
}
