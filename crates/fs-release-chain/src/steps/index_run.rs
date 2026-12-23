//! Pattern: State (one index run: wait until none is in flight, dispatch, wait for success; done at once when all is served).

use std::time::Duration;

use crate::ctx::Ctx;
use crate::index_repo::{self, Planned, INDEX_REPO};
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{index_dryrun, Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// Dispatches the index workflow of the registry repo, never while another index run is not completed.
pub struct IndexRun;

/// Asks `probe` with a growing gap until it answers, at most until `deadline` (one for all waits of the step).
fn until<T>(
    ctx: &Ctx,
    deadline: Duration,
    what: &str,
    mut probe: impl FnMut() -> Result<Option<T>, Stop>,
) -> Result<T, Stop> {
    let mut gap = ctx.timing.poll;
    loop {
        if let Some(found) = probe()? {
            return Ok(found);
        }
        if ctx.clock.now() >= deadline {
            return Err(too_long(ctx, what));
        }
        ctx.clock.sleep(gap);
        gap = (gap + gap / 2).min(ctx.timing.poll_max);
    }
}

fn too_long(ctx: &Ctx, what: &str) -> Stop {
    Stop::halt(
        "index-timeout",
        format!(
            "a look at the runs of {INDEX_REPO} (waited {} min for {what})",
            ctx.timing.total_limit.as_secs() / 60
        ),
    )
}

fn served_note(planned: &[Planned]) -> Note {
    Note::text(format!(
        "all {} planned crate version(s) are already in {INDEX_REPO}: no run dispatched",
        planned.len()
    ))
}

impl Step for IndexRun {
    fn meta(&self) -> Meta {
        Meta {
            name: "index-run",
            risk: Risk::Publish,
            reach: Reach::Public,
            preview: "ONE index run of fs-crates enters {{tag}} of {{repo}} into the registry.",
            undo: "none (a version can only be yanked)",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        if !index_repo::is_registry_crate(f.ctx, f.head)? {
            return Ok(Note::text(index_repo::not_a_crate(f.ctx)));
        }
        // An index run never goes ahead of a red or unfinished base branch at the tagged commit.
        super::all_green::judge_head(f, Some(&f.ctx.target.base), false, crate::green::Gate::Tag)?;
        let planned = index_dryrun::planned(f)?;
        let deadline = f.ctx.clock.now() + f.ctx.timing.total_limit;
        loop {
            if index_repo::missing(f.ctx, &planned)?.is_empty() {
                return Ok(served_note(&planned));
            }
            until(f.ctx, deadline, "another index run to end", || {
                Ok(index_repo::in_flight(f.ctx)?.is_empty().then_some(()))
            })?;
            // The run we waited for may have entered them.
            if index_repo::missing(f.ctx, &planned)?.is_empty() {
                return Ok(served_note(&planned));
            }
            let id = index_repo::dispatch(f.ctx)?;
            let conclusion = until(f.ctx, deadline, "the index run", || {
                let s = index_repo::state(f.ctx, id)?;
                Ok((s.status == "completed").then(|| s.conclusion.unwrap_or_default()))
            })?;
            match conclusion.as_str() {
                "success" => return Ok(Note::text(format!("index run #{id} green"))),
                // GitHub cancels a WAITING run when a newer one arrives (the schedule starts them): go round again.
                "cancelled" if f.ctx.clock.now() < deadline => {}
                "cancelled" => return Err(too_long(f.ctx, "an index run that is not cancelled")),
                _ => return Err(Stop::red(format!("index run #{id} ended {conclusion}"))),
            }
        }
    }
}
