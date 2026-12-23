//! Pattern: Template Method – the landing asks for the FULL run of a workflow a push skips on purpose; it finds it, waits for it or starts it.
//!
//! CI relief CR-2: a push to a branch runs the cheap legs only; the Windows legs and the like run on `main`, on tags and on `workflow_dispatch`.
//! The profile (`full_on_land`) names the workflows. A landing needs a real `success` of a `workflow_dispatch` run at EXACTLY the head: a
//! cheap push run never counts (GitHub reports a skipped leg as passing, so this step does not look at legs but at the kind of run).

use crate::gh::{self, Run};
use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::profile::Profile;
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// Every workflow of `full_on_land` has a successful `workflow_dispatch` run at the head, else it is started and the step halts.
pub struct FullRun;

/// The newest run of `workflow` at the head that a person or the tool started by hand (the full one).
fn newest_full<'a>(runs: &'a [Run], workflow: &str) -> Option<&'a Run> {
    runs.iter()
        .filter(|r| {
            r.workflow.eq_ignore_ascii_case(workflow)
                && r.event == "workflow_dispatch"
                && !r.head_sha.is_empty()
        })
        .max_by_key(|r| r.id)
}

impl Step for FullRun {
    fn meta(&self) -> Meta {
        Meta {
            name: "full-run",
            risk: Risk::Start,
            reach: Reach::Shared,
            preview: "The full run of every workflow the profile names (`full_on_land`) is started for {{sha}} and must be green before the landing.",
            undo: "none (a run can be cancelled)",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        judge(f, true)
    }
}

/// `merge-ff` asks the same question but never starts a run: the landing itself refuses a head without its full run.
pub(super) fn require(f: &Frame) -> StepResult {
    judge(f, false)
}

fn judge(f: &Frame, start: bool) -> StepResult {
    let Some(profile) = Profile::load_optional(f.ctx, f.head)? else {
        return Ok(Note::text("no .fs/release.toml: no full run asked"));
    };
    if profile.full_on_land.is_empty() {
        return Ok(Note::text("the profile asks no full run"));
    }
    let t = &f.ctx.target;
    let runs: Vec<Run> = gh::list_runs_of(f.ctx, &t.slug, f.head)?
        .into_iter()
        .filter(|r| r.head_sha == f.head)
        .collect();
    let mut waiting = Vec::new();
    for w in &profile.full_on_land {
        match newest_full(&runs, w) {
            Some(r) if r.status == "completed" && r.conclusion == "success" => {}
            Some(r) if r.status == "completed" => {
                return Err(Stop::red(format!(
                    "the full run of {w} #{} is {} at {} (not run is never green)",
                    r.id,
                    r.conclusion,
                    short(f.head)
                )));
            }
            Some(_) => waiting.push(w.clone()),
            None if !start => {
                return Err(Stop::halt(
                        "full-run-missing",
                        format!(
                            "a `workflow_dispatch` run of {w} for {} (run the step full-run first; a push run is not the full one)",
                            short(f.head)
                        ),
                    ));
            }
            None => {
                if git::remote_branch(f.ctx, &t.repo_dir, &t.branch)?.as_deref() != Some(f.head) {
                    return Err(Stop::red(format!(
                            "{} is not at {} on the remote: the full run of {w} would run for another commit",
                            t.branch,
                            short(f.head)
                        )));
                }
                crate::gh_dispatch::dispatch_on(
                    f.ctx,
                    &t.slug,
                    &format!("{w}.yml"),
                    Some(&t.branch),
                )?;
                waiting.push(w.clone());
            }
        }
    }
    if waiting.is_empty() {
        Ok(Note::text(format!(
            "the full run of {} is green at {}",
            profile.full_on_land.join(", "),
            short(f.head)
        )))
    } else {
        Err(Stop::halt(
            "ci-pending",
            format!(
                "the full run of {} to finish (then full-run again)",
                waiting.join(", ")
            ),
        ))
    }
}
