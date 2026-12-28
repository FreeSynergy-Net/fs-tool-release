//! Pattern: Facade – what the decision of one candidate needs from the world: git in the worktree of the head, `gh` for the event list, the existing steps `identity` and `all-green` (run as they are,
//! no second copy of their rules), the class data of the tool checkout and the own update log. Reads only; the dry run changes no ref.

use std::fs;
use std::path::Path;

use fs_tool_allow_list::Listed;

use super::candidates::Candidate;
use super::class::{changes_from_name_status, mark_loosened, rows_needed};
use super::limit::{updates_in_events, updates_in_log, Limit};
use super::plan::Facts;
use crate::ctx::Ctx;
use crate::git;
use crate::ledger::Ledger;
use crate::steps::{AllGreen, Frame, Identity, Step};

/// The slugs of the tool repos (the release repo and the CI repo), whose own changes are always security.
const TOOL_REPOS: [&str; 2] = [
    "FreeSynergy-Net/fs-tool-release",
    "FreeSynergy-Net/fs-tool-ci",
];

/// A stop while gathering: the step that could not be answered and the words.
pub struct Unanswered {
    pub step: &'static str,
    pub why: String,
}

fn unanswered(step: &'static str, why: impl std::fmt::Display) -> Unanswered {
    Unanswered {
        step,
        why: why.to_string(),
    }
}

/// The UTC day (`YYYY-MM-DD`) of a time in seconds since the epoch.
#[must_use]
pub fn utc_day(secs: i64) -> String {
    crate::audit::iso(secs).chars().take(10).collect()
}

/// The early facts for `c` (git only); the identity, the limit and the CI come from `late`. `release_dir` holds the class data.
///
/// # Errors
/// The first thing that cannot be read.
pub fn facts(ctx: &Ctx, c: &Candidate, release_dir: &Path) -> Result<Facts, Unanswered> {
    let dir = c
        .dir
        .as_deref()
        .ok_or_else(|| unanswered("head", "the row names no worktree for the head"))?;
    let now = ctx.target.now_secs;
    let worktree_head = git::out(ctx, dir, &["rev-parse", "HEAD"]).ok();
    git::fetch(ctx, dir, "main")
        .map_err(|e| unanswered("head-ff", format!("fetch of main: {e:?}")))?;
    let remote_main = git::remote_branch(ctx, dir, "main")
        .map_err(|e| unanswered("head-ff", format!("{e:?}")))?;
    let is_ff = match (&remote_main, &worktree_head) {
        (Some(m), Some(h)) => git::is_ancestor(ctx, dir, m, h).unwrap_or(false),
        _ => false,
    };
    let range = format!("origin/main..{}", c.head);
    let names = git::out(ctx, dir, &["diff", "--name-status", "-M", &range])
        .map_err(|e| unanswered("rows-found", format!("{e:?}")))?;
    let patch = git::out(ctx, dir, &["diff", "-U0", "-M", &range])
        .map_err(|e| unanswered("rows-found", format!("{e:?}")))?;
    let mut changes = changes_from_name_status(&names);
    mark_loosened(&mut changes, &patch);
    let data = fs::read_to_string(release_dir.join("data/review-depth.toml"))
        .map_err(|e| unanswered("rows-found", format!("data/review-depth.toml: {e}")))
        .and_then(|t| fs_tool_review_depth::parse(&t).map_err(|e| unanswered("rows-found", e)))?;
    let listed = Listed::load(&release_dir.join("data/security-list.toml"), &c.repo);
    let (needed, class_note) = rows_needed(&changes, &data, &listed, &ctx.target.slug, &TOOL_REPOS);

    Ok(Facts {
        worktree_head,
        remote_main,
        is_ff,
        identity_ok: true,
        rows_needed: needed,
        class_note,
        used_today: 0,
        limit: u32::MAX,
        ci_green: true,
        ci_note: String::new(),
        now,
    })
}

/// The expensive facts, read only for a head that passed the early checks: the identity script, the day limit with the event list, and the CI runs of the exact head.
///
/// # Errors
/// The first thing that cannot be read.
pub fn late(
    ctx: &Ctx,
    c: &Candidate,
    f: &mut Facts,
    release_dir: &Path,
    log: &Path,
    state_dir: &Path,
) -> Result<(), Unanswered> {
    let ledger = Ledger::new(state_dir, "auto-push");
    let frame = Frame {
        ctx,
        ledger: &ledger,
        head: &c.head,
    };
    f.identity_ok = Identity.run(&frame).is_ok();
    let now = ctx.target.now_secs;
    let limit_text = fs::read_to_string(release_dir.join("data/push-limit.toml"))
        .map_err(|e| unanswered("push-day-limit", format!("data/push-limit.toml: {e}")))?;
    let limit = Limit::parse(&limit_text)
        .map_err(|e| unanswered("push-day-limit", e))?
        .of(&c.repo);
    let day = utc_day(now);
    let path = format!("repos/{}/events?per_page=100", ctx.target.slug);
    let events = crate::gh::gh(ctx, &["api", "--paginate", &path])
        .map_err(|e| unanswered("push-day-limit", format!("{e:?}")))?;
    if !events.ok() {
        return Err(unanswered(
            "push-day-limit",
            format!("gh api events: {}", events.first_error()),
        ));
    }
    let by_events =
        updates_in_events(&events.stdout, &day).map_err(|e| unanswered("push-day-limit", e))?;
    let by_log = updates_in_log(&fs::read_to_string(log).unwrap_or_default(), &day, &c.repo);
    let used_today = by_events.max(by_log);

    f.limit = limit;
    f.used_today = used_today;
    let green = AllGreen.run(&frame);
    f.ci_green = green.is_ok();
    f.ci_note = green.err().map_or_else(String::new, |s| format!("{s:?}"));
    Ok(())
}
