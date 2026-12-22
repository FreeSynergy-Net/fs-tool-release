//! Pattern: Adapter (the `gh` command line behind small typed calls; the only place that knows its flags and JSON).

use serde::Deserialize;

use crate::ctx::Ctx;
use crate::outcome::Stop;
use crate::sys::{Cmd, Out};

/// One workflow run as `gh run list --json` reports it.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Run {
    #[serde(rename = "databaseId")]
    pub id: u64,
    #[serde(rename = "workflowName", default)]
    pub workflow: String,
    pub status: String,
    #[serde(default)]
    pub conclusion: String,
    #[serde(rename = "headSha", default)]
    pub head_sha: String,
    #[serde(rename = "headBranch", default)]
    pub head_branch: String,
    /// What started the run (`push`, `workflow_dispatch`, ...).
    #[serde(default)]
    pub event: String,
}

/// Draft and pre-release flags of a release.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
pub struct ReleaseState {
    #[serde(rename = "isDraft")]
    pub draft: bool,
    #[serde(rename = "isPrerelease")]
    pub prerelease: bool,
}

pub(crate) fn gh(ctx: &Ctx, args: &[&str]) -> Result<Out, Stop> {
    let cmd = Cmd {
        program: "gh".into(),
        args: args.iter().map(|a| (*a).to_string()).collect(),
        ..Cmd::default()
    };
    Ok(ctx.runner.run(&cmd)?)
}

/// Waits until the rate limit allows another query, then records the time. At most one run query per `poll` time.
pub(crate) fn throttle(ctx: &Ctx) {
    let now = ctx.clock.now();
    if let Some(last) = ctx.last_query.get() {
        let next = last + ctx.timing.poll;
        if next > now {
            ctx.clock.sleep(next.saturating_sub(now));
        }
    }
    ctx.last_query.set(Some(ctx.clock.now()));
}

/// One run as the REST list (`actions/runs`) reports it.
#[derive(Debug, Deserialize)]
struct RestRun {
    id: u64,
    #[serde(default)]
    name: String,
    status: String,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    head_sha: String,
    #[serde(default)]
    head_branch: Option<String>,
    #[serde(default)]
    event: String,
}

#[derive(Debug, Deserialize)]
struct RestRuns {
    workflow_runs: Vec<RestRun>,
}

/// The runs of a REST query through the reader (counted, cached, gated by the budget).
///
/// # Errors
/// [`Stop::Red`] when the answer is not the expected JSON; the gate's [`Stop::Halt`] (`github-budget`, with `retry-after`) passes through.
fn rest_runs(ctx: &Ctx, slug: &str, query: &str) -> Result<Option<Vec<Run>>, Stop> {
    let Some(setup) = &ctx.reader else {
        return Ok(None);
    };
    let path = format!("repos/{slug}/actions/runs?{query}");
    let answer = crate::reader::read(
        ctx.runner,
        &setup.profile,
        &crate::reader::SystemWall,
        &setup.dir,
        &setup.session,
        &crate::reader::Request::of(path),
    )?;
    if answer.status != 200 {
        return Err(Stop::red(format!(
            "gh api actions/runs: HTTP {}",
            answer.status
        )));
    }
    let rest: RestRuns = serde_json::from_str(&answer.body)
        .map_err(|e| Stop::red(format!("gh api actions/runs: bad answer ({e})")))?;
    Ok(Some(
        rest.workflow_runs
            .into_iter()
            .map(|r| Run {
                id: r.id,
                workflow: r.name,
                status: r.status,
                conclusion: r.conclusion.unwrap_or_default(),
                head_sha: r.head_sha,
                head_branch: r.head_branch.unwrap_or_default(),
                event: r.event,
            })
            .collect(),
    ))
}

/// The newest runs of a repo (one query, throttled; through the reader when the context has one).
///
/// # Errors
/// [`Stop::Red`] when `gh` fails or answers something that is not the expected JSON.
pub fn list_runs(ctx: &Ctx, slug: &str) -> Result<Vec<Run>, Stop> {
    if let Some(runs) = rest_runs(ctx, slug, "per_page=50")? {
        return Ok(runs);
    }
    throttle(ctx);
    let fields = "databaseId,workflowName,status,conclusion,headSha,headBranch,event";
    let o = gh(
        ctx,
        &[
            "run", "list", "--repo", slug, "--limit", "50", "--json", fields,
        ],
    )?;
    if !o.ok() {
        return Err(Stop::red(format!("gh run list: {}", o.first_error())));
    }
    serde_json::from_str(&o.stdout).map_err(|e| Stop::red(format!("gh run list: bad answer ({e})")))
}

/// Every run of ONE commit (`head_sha`, the FULL sha, high limit): runs of the head are never pushed out of the window by newer runs of
/// other commits.
///
/// # Errors
/// As [`list_runs`].
pub fn list_runs_of(ctx: &Ctx, slug: &str, sha: &str) -> Result<Vec<Run>, Stop> {
    if let Some(runs) = rest_runs(ctx, slug, &format!("head_sha={sha}&per_page=100"))? {
        return Ok(runs);
    }
    throttle(ctx);
    let fields = "databaseId,workflowName,status,conclusion,headSha,headBranch,event";
    let o = gh(
        ctx,
        &[
            "run", "list", "--repo", slug, "--commit", sha, "--limit", "200", "--json", fields,
        ],
    )?;
    if !o.ok() {
        return Err(Stop::red(format!("gh run list: {}", o.first_error())));
    }
    serde_json::from_str(&o.stdout).map_err(|e| Stop::red(format!("gh run list: bad answer ({e})")))
}

/// First error line of the failed steps of a run (what the log says is wrong), or a fixed hint when there is none.
///
/// # Errors
/// [`Stop::Red`] when `gh` cannot be started.
pub fn failed_line(ctx: &Ctx, slug: &str, id: u64) -> Result<String, Stop> {
    let o = gh(
        ctx,
        &[
            "run",
            "view",
            &id.to_string(),
            "--repo",
            slug,
            "--log-failed",
        ],
    )?;
    Ok(if o.ok() {
        o.first_error()
    } else {
        format!("run {id} failed (log not readable)")
    })
}

/// Starts the failed jobs of a run again.
///
/// # Errors
/// [`Stop::Red`] when `gh` refuses.
pub fn rerun(ctx: &Ctx, slug: &str, id: u64) -> Result<(), Stop> {
    let o = gh(
        ctx,
        &["run", "rerun", &id.to_string(), "--repo", slug, "--failed"],
    )?;
    if o.ok() {
        Ok(())
    } else {
        Err(Stop::red(format!("gh run rerun: {}", o.first_error())))
    }
}

/// Draft and pre-release state of a release, or `None` when the tag has no release yet.
///
/// # Errors
/// [`Stop::Red`] when the answer is not JSON.
pub fn release_state(ctx: &Ctx, slug: &str, tag: &str) -> Result<Option<ReleaseState>, Stop> {
    let o = gh(
        ctx,
        &[
            "release",
            "view",
            tag,
            "--repo",
            slug,
            "--json",
            "isDraft,isPrerelease",
        ],
    )?;
    if !o.ok() {
        return Ok(None);
    }
    serde_json::from_str(&o.stdout)
        .map(Some)
        .map_err(|e| Stop::red(format!("gh release view: bad answer ({e})")))
}

/// One file of a release.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
}

/// Draft flag and files of a release.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ReleaseFiles {
    #[serde(rename = "isDraft")]
    pub draft: bool,
    pub assets: Vec<Asset>,
}

/// The release of a tag with its files, or `None` when the tag has no release.
///
/// # Errors
/// [`Stop::Red`] when the answer is not JSON.
pub fn release_files(ctx: &Ctx, slug: &str, tag: &str) -> Result<Option<ReleaseFiles>, Stop> {
    let o = gh(
        ctx,
        &[
            "release",
            "view",
            tag,
            "--repo",
            slug,
            "--json",
            "isDraft,assets",
        ],
    )?;
    if !o.ok() {
        return Ok(None);
    }
    serde_json::from_str(&o.stdout)
        .map(Some)
        .map_err(|e| Stop::red(format!("gh release view: bad answer ({e})")))
}

/// Publishes a draft release (as pre-release when asked).
///
/// # Errors
/// [`Stop::Red`] when `gh` refuses.
pub fn publish(ctx: &Ctx, slug: &str, tag: &str, prerelease: bool) -> Result<(), Stop> {
    let mut args = vec!["release", "edit", tag, "--repo", slug, "--draft=false"];
    if prerelease {
        args.push("--prerelease");
    }
    let o = gh(ctx, &args)?;
    if o.ok() {
        Ok(())
    } else {
        Err(Stop::red(format!("gh release edit: {}", o.first_error())))
    }
}

/// Starts a workflow by hand (`workflow_dispatch`).
///
/// # Errors
/// [`Stop::Red`] when `gh` refuses.
pub fn dispatch(ctx: &Ctx, slug: &str, workflow: &str) -> Result<(), Stop> {
    let o = gh(ctx, &["workflow", "run", workflow, "--repo", slug])?;
    if o.ok() {
        Ok(())
    } else {
        Err(Stop::red(format!("gh workflow run: {}", o.first_error())))
    }
}

/// Starts a workflow by hand on a branch (`workflow_dispatch`, `--ref`): the run is of the head of that branch.
///
/// # Errors
/// [`Stop::Red`] when `gh` refuses.
pub fn dispatch_on(ctx: &Ctx, slug: &str, workflow: &str, branch: &str) -> Result<(), Stop> {
    let o = gh(
        ctx,
        &["workflow", "run", workflow, "--repo", slug, "--ref", branch],
    )?;
    if o.ok() {
        Ok(())
    } else {
        Err(Stop::red(format!("gh workflow run: {}", o.first_error())))
    }
}
