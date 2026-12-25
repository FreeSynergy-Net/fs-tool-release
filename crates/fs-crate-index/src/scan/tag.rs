//! Pattern: Pipeline - the steps of `scan` for ONE tag: `prepare` (check, CI gate, checkout, source gate, dependencies) and `build` (package, semver gate, plan line).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};
use semver::Version;

use super::unit::{deps_of, Unit};
use super::{ScanArgs, ScanReport};
use crate::allow::Allow;
use crate::allow::{url_of, TagInfo};
use crate::ci_job::Gh;
use crate::plan::RepoPlan;
use crate::publish::{git_out, lock_tracked, package};
use crate::semver::{gate_skipping, work_for, Outcome, SemverArgs};
use crate::skip_run::SkipRun;
use crate::waiver;
use fs_tool_pointer_text::PointerRules;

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

/// The source gates for a checkout without a tracked lock (the lock would otherwise carry the rule): `fs-ci check-sources` in block mode; no binary or a finding is an error.
fn source_gate(a: &ScanArgs, dir: &Path) -> Result<()> {
    let Some(bin) = &a.sources_gate else {
        bail!("no Cargo.lock is tracked (a library), so cargo package runs without --locked, and no --sources-gate binary was given: the source gates must run, not run is never green");
    };
    let out = std::process::Command::new(bin)
        .args(["check-sources"])
        .arg(dir)
        // the gate needs no GitHub access, and its stderr is shown in the error: it never gets the token of the scan step
        .env_remove("GH_TOKEN")
        .args(["--kind", "library", "--mode", "block", "--allow"])
        .arg(&a.allow)
        .output()
        .context("cannot start the source gate")?;
    ensure!(
        out.status.success(),
        "source gates red (no tracked Cargo.lock, so they carry the supply-chain rule), exit {}:\nstdout:\n{}\nstderr:\n{}",
        out.status
            .code()
            .map_or_else(|| "by signal".to_string(), |c| c.to_string()),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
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

/// Everything before packaging; `None` = nothing to do for this tag.
pub(super) fn prepare(
    a: &ScanArgs,
    s: &RepoPlan,
    t: &TagInfo,
    rep: &mut ScanReport,
) -> Result<Option<Unit>> {
    let commit = unmoved_commit(&a.registry_dir, &s.repo, t)?;
    // a per-crate tag `<crate>-vX.Y.Z` releases ONLY that crate (its own version, its own baseline); the lockstep tag `vX.Y.Z` releases every package of the repo at that version
    let wanted: Vec<String> = s
        .packages_at(&t.version)
        .into_iter()
        .filter(|p| t.krate.as_ref().is_none_or(|k| k == p))
        .collect();
    let pending = pending_packages(&a.registry_dir, &wanted, &t.version)?;
    if pending.is_empty() || !ci_green(a, &s.repo, t, commit, rep)? {
        return Ok(None);
    }
    let dir = checkout_tag(a, &s.repo, t, commit)?;
    if !lock_tracked(&dir) {
        source_gate(a, &dir)?;
    }
    Ok(Some(Unit {
        part: None,
        repo: s.repo.clone(),
        tag: t.clone(),
        commit: commit.clone(),
        deps: deps_of(&dir, &pending)?,
        dir,
        wanted,
        pending,
        from_run: Vec::new(),
    }))
}

/// Packages the unit and writes the plan lines of its pending packages, dependencies first.
pub(super) fn build(
    a: &ScanArgs,
    u: &Unit,
    allow: &Allow,
    plan: &mut String,
    rep: &mut ScanReport,
) -> Result<()> {
    let name = u.dir.file_name().context("checkout without a name")?;
    let what = format!("{} {}", u.repo, u.tag.name);
    let began = std::time::Instant::now();
    let packaged = package(
        &u.dir,
        &u.wanted,
        &u.tag.version.to_string(),
        &a.work_dir.join(match &u.part {
            Some(p) => format!("target-{}-{p}", name.to_string_lossy()),
            None => format!("target-{}", name.to_string_lossy()),
        }),
    );
    super::timing::timing_note(rep, "package", &what, began);
    let files = packaged.with_context(|| {
        format!(
            "packaging {} at {} stopped; the allow list names these packages for the tag: {}; a package a tag does not have needs its line ended with `until=` (allowed-sources.txt of fs-crates)",
            u.repo,
            u.tag.name,
            u.wanted.join(", ")
        )
    })?;
    for p in &u.pending {
        let (_, f) = u
            .wanted
            .iter()
            .zip(&files)
            .find(|(w, _)| *w == p)
            .with_context(|| format!("{p} was not packaged"))?;
        let began = std::time::Instant::now();
        let judged = semver_outcome(a, u, allow, p);
        super::timing::timing_note(rep, "semver", &format!("{what} {p}"), began);
        let o = judged?;
        if let Some(note) = deferred_note(&o, plan, p, &u.tag.version) {
            rep.notes.push(note);
            continue;
        }
        rep.notes.push(o.line(p));
        enter_plan(a, u, p, f, plan)?;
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

/// The semver gate for one package of the checkout (with the `semver-skip` lines: only here, the index path); a gate that did not run is an error.
fn semver_outcome(a: &ScanArgs, u: &Unit, allow: &Allow, p: &str) -> Result<Outcome> {
    let version = &u.tag.version;
    let api = Gh {
        cmd: a.ci_cmd.clone(),
        patience: std::cell::Cell::new(crate::ci_job::PATIENCE),
    };
    let rules = if allow.package_skips.iter().any(|s| s.package == p) {
        a.tool_data
            .as_deref()
            .map(PointerRules::load)
            .transpose()
            .map_err(anyhow::Error::msg)?
    } else {
        None
    };
    let skip = SkipRun {
        skips: &allow.skips,
        package_skips: &allow.package_skips,
        pointers: rules.as_ref(),
        api: &api,
        repo: &u.repo,
        tag: &u.tag.name,
        commit: &u.commit,
        summary: a.step_summary.as_deref(),
    };
    let o = gate_skipping(
        &SemverArgs {
            registry: a.registry_dir.to_string_lossy().into_owned(),
            package: p.to_string(),
            source: u.dir.clone(),
            version: Some(version.clone()),
            semver_checks: a.semver_checks.clone(),
            work_dir: work_for(&a.work_dir, &format!("{p}-{version}")),
            strictly_lower: false,
            require_baseline: false,
        },
        &waiver::parse(waiver::SHIPPED)?,
        Some(&skip),
    )?;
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
fn enter_plan(a: &ScanArgs, u: &Unit, pkg: &str, file: &Path, plan: &mut String) -> Result<()> {
    let fname = file.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::copy(file, a.out.join(&fname))?;
    let _ = writeln!(
        plan,
        "{}\t{}\t{}\t{}\t{pkg}\t{}\t{fname}",
        u.repo, u.tag.name, u.tag.tag_object, u.commit, u.tag.version
    );
    Ok(())
}
