//! Pattern: State (one index run: wait until none is in flight, dispatch, wait for success; done at once when all is served).

use std::time::Duration;

use crate::ctx::Ctx;
use crate::index_repo::{self, Planned, INDEX_REPO};
use crate::meta::{Meta, Reach, Risk};
use crate::outcome::{Note, StepResult, Stop};
use crate::steps::{index_dryrun, Frame, Step};

/// Dispatches the index workflow of the registry repo, never while another index run is not completed.
pub struct IndexRun;

/// Asks `probe` with a growing gap until it answers, at most for the total limit of the run.
fn until<T>(
    ctx: &Ctx,
    what: &str,
    mut probe: impl FnMut() -> Result<Option<T>, Stop>,
) -> Result<T, Stop> {
    let began = ctx.clock.now();
    let mut gap: Duration = ctx.timing.poll;
    loop {
        if let Some(found) = probe()? {
            return Ok(found);
        }
        if ctx.clock.now().saturating_sub(began) >= ctx.timing.total_limit {
            return Err(Stop::halt(
                "index-timeout",
                format!(
                    "a look at the runs of {INDEX_REPO} (waited {} min for {what})",
                    ctx.timing.total_limit.as_secs() / 60
                ),
            ));
        }
        ctx.clock.sleep(gap);
        gap = (gap + gap / 2).min(ctx.timing.poll_max);
    }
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
        if !index_repo::is_registry_crate(f.ctx)? {
            return Ok(Note::text(index_repo::not_a_crate(f.ctx)));
        }
        let planned = index_dryrun::planned(f)?;
        if index_repo::missing(f.ctx, &planned)?.is_empty() {
            return Ok(served_note(&planned));
        }
        until(f.ctx, "another index run to end", || {
            Ok(index_repo::in_flight(f.ctx)?.is_empty().then_some(()))
        })?;
        // The run we waited for may have entered them.
        if index_repo::missing(f.ctx, &planned)?.is_empty() {
            return Ok(served_note(&planned));
        }
        let id = index_repo::dispatch(f.ctx)?;
        let conclusion = until(f.ctx, "the index run", || {
            let s = index_repo::state(f.ctx, id)?;
            Ok((s.status == "completed").then(|| s.conclusion.unwrap_or_default()))
        })?;
        if conclusion != "success" {
            return Err(Stop::red(format!("index run #{id} ended {conclusion}")));
        }
        Ok(Note::text(format!("index run #{id} green")))
    }
}
