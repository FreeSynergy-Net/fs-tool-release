//! Pattern: Facade – the second look at the CI runs of a branch (the push runs of the base branch), beside the per-commit list of `gh`.

use crate::ctx::Ctx;
use crate::gh::{gh, rest_runs, throttle, Run};
use fs_tool_sys::outcome::Stop;

/// The newest PUSH runs of one branch (`branch`, `event=push`): the look that does not depend on GitHub's per-commit index. After a fast-forward the
/// runs of the main push can be missing in the per-commit list for a while (all-green-main said GREEN at 95b3a4d9 from the branch runs alone, 30 s
/// after the main runs were created); the branch list shows them.
///
/// # Errors
/// As [`list_runs`].
pub fn list_push_runs_of_branch(ctx: &Ctx, slug: &str, branch: &str) -> Result<Vec<Run>, Stop> {
    if let Some(runs) = rest_runs(
        ctx,
        slug,
        &format!("branch={branch}&event=push&per_page=50"),
    )? {
        return Ok(runs);
    }
    throttle(ctx);
    let fields = "databaseId,workflowName,status,conclusion,headSha,headBranch,event";
    let o = gh(
        ctx,
        &[
            "run", "list", "--repo", slug, "--branch", branch, "--event", "push", "--limit", "50",
            "--json", fields,
        ],
    )?;
    if !o.ok() {
        return Err(Stop::red(format!("gh run list: {}", o.first_error())));
    }
    serde_json::from_str(&o.stdout).map_err(|e| Stop::red(format!("gh run list: bad answer ({e})")))
}
