//! Pattern: Facade – one command in front of the GitHub, git and profile calls that decide whether a head is green; the
//! decision itself is the pure Specification in `green`.

use std::collections::BTreeSet;
use std::fs;

use crate::gh;
use crate::git::{self, short};
use crate::green::{self, Gate, Input};
use crate::meta::{Meta, Reach, Risk};
use crate::profile::Profile;
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};
use fs_tool_sys::owner;

/// Every run of the exact head commit must be green: nothing that did not run counts.
pub struct AllGreen;

/// The same rule for `main` after the fast-forward: only runs ON the base branch for exactly the head count, so the check
/// cannot be satisfied by the branch runs of the same commit; no run on main yet is `ci-missing` (HALT).
pub struct AllGreenMain;

/// Commits (other than the head) among the runs whose tree is the tree of the head.
fn tree_equal(f: &Frame, runs: &[gh::Run]) -> BTreeSet<String> {
    let dir = &f.ctx.target.repo_dir;
    let tree = |sha: &str| {
        let spec = format!("{sha}^{{tree}}");
        git::raw(f.ctx, dir, &["rev-parse", "--verify", "--quiet", &spec])
            .ok()
            .filter(fs_tool_sys::sys::Out::ok)
            .map(|o| o.stdout.trim().to_string())
    };
    let Some(mine) = tree(f.head) else {
        return BTreeSet::new();
    };
    let others: BTreeSet<&str> = runs
        .iter()
        .map(|r| r.head_sha.as_str())
        .filter(|s| !s.is_empty() && *s != f.head)
        .collect();
    others
        .into_iter()
        .filter(|s| tree(s).as_deref() == Some(mine.as_str()))
        .map(str::to_string)
        .collect()
}

/// The names of the tag refs of the remote: a run of another tag is told by this list, never by the shape of a branch name. A remote that
/// cannot be asked gives an EMPTY list, which only means no run is skipped (the old, stricter look).
fn remote_tags(f: &Frame) -> BTreeSet<String> {
    let o = git::raw(
        f.ctx,
        &f.ctx.target.repo_dir,
        &["ls-remote", "--tags", "--refs", "origin"],
    );
    match o {
        Ok(o) if o.ok() => o
            .stdout
            .lines()
            .filter_map(|l| {
                l.split_once("refs/tags/")
                    .map(|(_, t)| t.trim().to_string())
            })
            .collect(),
        _ => BTreeSet::new(),
    }
}

/// Leaves the evidence block next to the run log, so a person can copy it whatever the result was.
fn keep(f: &Frame, block: &str, only_branch: Option<&str>) -> String {
    // one file per step: `all-green` (the branch look) and `all-green-main` (after the fast-forward) must not overwrite each other
    let step = if only_branch.is_some() {
        "all-green-main"
    } else {
        "all-green"
    };
    let path = f
        .ctx
        .target
        .state_dir
        .join(format!("{step}-{}.txt", short(f.head)));
    let _ = fs::create_dir_all(&f.ctx.target.state_dir);
    match fs::write(&path, block) {
        Ok(()) => path.display().to_string(),
        Err(_) => "(evidence file not written)".to_string(),
    }
}

/// The check of main counts a run of ANOTHER branch (the branch the head was reviewed on) only when no job of it failed or was cancelled (the
/// conditions of the old lint reuse job, Advisor3 M1). A job that was skipped by its own `if` is legitimate (the Windows caller skips one of its
/// two jobs by design) and counts; a push run cannot carry inputs that switch a job off.
fn jobs_look(f: &Frame, slug: &str, base: &str, e: &green::Evidence) -> Result<(), Stop> {
    for c in e.counted().iter().filter(|c| c.branch != base && !c.exempt) {
        crate::gh::throttle(f.ctx);
        let path = format!("repos/{slug}/actions/runs/{}/jobs?per_page=100", c.id);
        let o = crate::gh::gh(
            f.ctx,
            &[
                "api",
                &path,
                "-q",
                "[.jobs[] | select(.conclusion != \"success\" and .conclusion != \"skipped\")] | length",
            ],
        )?;
        if !o.ok() {
            return Err(Stop::red(format!("gh api {path}: {}", o.first_error())));
        }
        if o.stdout.trim() != "0" {
            return Err(Stop::red(format!(
                "run #{} on {} has {} job(s) that are neither success nor skipped (failed or cancelled): not proof for {base}",
                c.id,
                c.branch,
                o.stdout.trim()
            )));
        }
    }
    Ok(())
}

/// The judgement of all commands that look at CI. `only_branch` limits the runs to that branch (main) and to exactly the head.
/// `strict_owner`: only repos of the current organisation (the landing commands); `merge-ff` of the release chain is held by
/// the pre-approved list and passes `false`.
pub(super) fn judge_head(
    f: &Frame,
    only_branch: Option<&str>,
    strict_owner: bool,
    gate: Gate,
) -> StepResult {
    let slug = &f.ctx.target.slug;
    if strict_owner && !owner::is_current_org(slug) {
        return Err(Stop::red(format!(
            "{slug} is not a repo of FreeSynergy-Net (owner check): nothing counts as green there"
        )));
    }
    let profile = Profile::load_optional(f.ctx, f.head)?;
    let mut runs = gh::list_runs_of(f.ctx, slug, f.head)?;
    if only_branch.is_none() {
        // Runs of a commit with the same tree count too; they are not found by `--commit`.
        for r in gh::list_runs(f.ctx, slug)? {
            if !runs.iter().any(|o| o.id == r.id) {
                runs.push(r);
            }
        }
    }
    if let Some(base) = only_branch {
        // The per-commit list can miss the push runs of the base branch for a while after the fast-forward; the branch list is a second look.
        for r in crate::gh_branch::list_push_runs_of_branch(f.ctx, slug, base)? {
            if r.head_sha == f.head && !runs.iter().any(|o| o.id == r.id) {
                runs.push(r);
            }
        }
    }
    let equal = tree_equal(f, &runs);
    let tags = remote_tags(f);
    let none = Vec::new();
    let input = Input {
        slug,
        head: f.head,
        runs: &runs,
        tree_equal: &equal,
        required: profile.as_ref().map_or(&none, |p| &p.required),
        not_applicable: profile.as_ref().map_or(&none, |p| &p.not_applicable),
        defaulted: profile.is_none(),
        only_branch,
        families: profile.as_ref().map_or(&[], |p| &p.os_families),
        gate,
        tags: &tags,
        own_tag: &f.ctx.target.tag(),
    };
    let judged = green::judge(&input).and_then(|e| {
        if let Some(base) = only_branch {
            jobs_look(f, slug, base, &e)?;
        }
        Ok(e)
    });
    match judged {
        Ok(e) => {
            let file = keep(f, e.block(), only_branch);
            let what =
                only_branch.map_or_else(|| "all runs".to_string(), |b| format!("all runs on {b}"));
            Ok(Note::text(format!(
                "{what} of {} green, evidence in {file}",
                short(f.head)
            ))
            .with("evidence", e.block()))
        }
        Err(stop) => {
            let verdict = if matches!(stop, Stop::Red { .. }) {
                "RED"
            } else {
                "HALT"
            };
            let file = keep(f, &green::explain(&input, verdict), only_branch);
            Err(match stop {
                Stop::Red { line } => Stop::red(format!("{line}; evidence in {file}")),
                Stop::Halt { reason, needs } => {
                    Stop::halt(&reason, format!("{needs}; evidence in {file}"))
                }
            })
        }
    }
}

impl Step for AllGreen {
    fn meta(&self) -> Meta {
        Meta {
            name: "all-green",
            risk: Risk::View,
            reach: Reach::Shared,
            preview: "Every run of {{sha}} on GitHub is looked at; only success counts.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        judge_head(f, None, true, Gate::Land)
    }
}

impl Step for AllGreenMain {
    fn meta(&self) -> Meta {
        Meta {
            name: "all-green-main",
            risk: Risk::View,
            reach: Reach::Shared,
            preview: "Every run of {{sha}} ON {{base}} is looked at after the fast-forward; only success counts.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        judge_head(f, Some(&f.ctx.target.base), true, Gate::Land)
    }
}
