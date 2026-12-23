//! Pattern: Adapter (the `gh workflow run` call: start a workflow by hand; split from `gh.rs` for its size).

use crate::ctx::Ctx;
use crate::gh::gh;
use fs_tool_sys::outcome::Stop;

/// Starts a workflow by hand (`workflow_dispatch`), on the default branch.
///
/// # Errors
/// [`Stop::Red`] when `gh` refuses.
pub fn dispatch(ctx: &Ctx, slug: &str, workflow: &str) -> Result<(), Stop> {
    dispatch_on(ctx, slug, workflow, None)
}

/// Starts a workflow by hand on `branch` (`--ref`): the run is of the head of that branch.
///
/// # Errors
/// [`Stop::Red`] when `gh` refuses.
pub fn dispatch_on(
    ctx: &Ctx,
    slug: &str,
    workflow: &str,
    branch: Option<&str>,
) -> Result<(), Stop> {
    let mut args = vec!["workflow", "run", workflow, "--repo", slug];
    if let Some(b) = branch {
        args.extend(["--ref", b]);
    }
    let o = gh(ctx, &args)?;
    if o.ok() {
        Ok(())
    } else {
        Err(Stop::red(format!("gh workflow run: {}", o.first_error())))
    }
}
