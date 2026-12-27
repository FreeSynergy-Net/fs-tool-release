//! Pattern: Specification – every commit between `main` on the remote and the head has to stand in the range of a standing
//! YES row, or be acknowledged with a reason. The commits come from git, never from the text of a row.

use std::collections::BTreeSet;

use crate::approval::rows::{Row, Says};
use crate::ctx::Ctx;
use crate::git::{self, short};
use fs_tool_sys::outcome::Stop;

/// Commit messages with one of these cannot be acknowledged: only a YES row lifts them.
const MARKS: &[&str] = &["do not land", "not to land", "nicht landen", "not yet"];

/// `git --no-replace-objects`: a replace ref cannot hide a commit.
pub(crate) fn git_out(ctx: &Ctx, args: &[&str]) -> Result<String, Stop> {
    let all: Vec<&str> = std::iter::once("--no-replace-objects")
        .chain(args.iter().copied())
        .collect();
    git::out(ctx, &ctx.target.repo_dir, &all)
}

pub(crate) fn list(ctx: &Ctx, range: &str) -> Result<Vec<String>, Stop> {
    let text = git_out(ctx, &["rev-list", "--reverse", range])?;
    Ok(text.lines().map(str::to_string).collect())
}

/// The commits of `main..head`, `main` as the remote has it now. A FIRST landing (`first_landing`) has no `main` by definition: every commit of the head is to land (the root is covered by its create-main row).
fn to_land(ctx: &Ctx, head: &str, first_landing: bool) -> Result<Vec<String>, Stop> {
    let t = &ctx.target;
    if git_out(ctx, &["rev-parse", "--is-shallow-repository"])? != "false" {
        return Err(Stop::red(
            "a shallow clone hides commits: coverage cannot be judged",
        ));
    }
    let Some(main) = git::remote_branch(ctx, &t.repo_dir, &t.base)? else {
        if first_landing {
            return list(ctx, head);
        }
        return Err(Stop::red(format!("{} is not on the remote", t.base)));
    };
    git::fetch(ctx, &t.repo_dir, &t.base)?;
    list(ctx, &format!("{main}..{head}"))
}

/// The commits one YES row covers: its range when git counts what the row says, else only its head.
fn range_of(ctx: &Ctx, row: &Row, head: &str) -> BTreeSet<String> {
    let mut covered = BTreeSet::from([head.to_string()]);
    let Some((count, base)) = row.range() else {
        return covered;
    };
    let dir = &ctx.target.repo_dir;
    let Ok(base) = git::rev(ctx, dir, &format!("{base}^{{commit}}")) else {
        return covered;
    };
    if !git::is_ancestor(ctx, dir, &base, head).unwrap_or(false) {
        return covered;
    }
    if let Ok(commits) = list(ctx, &format!("{base}..{head}")) {
        if commits.len() == count {
            covered.extend(commits);
        }
    }
    covered
}

/// The commits of `main..head` that no standing YES row of `repo` covers, oldest first. A row is standing for a commit
/// while no later row withdraws its head or that commit.
///
/// # Errors
/// [`Stop::Red`] when git cannot say which commits there are.
pub fn uncovered(
    ctx: &Ctx,
    rows: &[Row],
    repo: &str,
    head: &str,
    first_landing: bool,
) -> Result<Vec<String>, Stop> {
    let open = to_land(ctx, head, first_landing)?;
    Ok(open_after_rows(ctx, rows, repo, open))
}

/// What of `open` no standing YES row of `repo` covers (the filter of [`uncovered`] for any list of commits).
#[must_use]
pub fn open_after_rows(ctx: &Ctx, rows: &[Row], repo: &str, mut open: Vec<String>) -> Vec<String> {
    let withdrawn = |from: usize, commit: &str| rows[from..].iter().any(|r| r.withdraws(commit));
    for (at, row) in rows.iter().enumerate() {
        if open.is_empty() {
            break;
        }
        let Some(top) = row.head() else {
            continue;
        };
        if !row.about(repo) || row.says(top) != Says::Yes || withdrawn(at + 1, top) {
            continue;
        }
        let covered = range_of(ctx, row, top);
        open.retain(|c| !covered.contains(c) || withdrawn(at + 1, c));
    }
    open
}

/// The message of a commit holds a mark that says it must not land.
///
/// # Errors
/// [`Stop::Red`] when git cannot show the commit.
pub fn marked(ctx: &Ctx, commit: &str) -> Result<bool, Stop> {
    let message = git_out(ctx, &["log", "-1", "--format=%B", commit])?;
    let flat = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let low = flat.to_ascii_lowercase();
    Ok(MARKS.iter().any(|m| low.contains(m)))
}

/// `abc1234 def5678`, for a line a person reads.
#[must_use]
pub fn shorts(commits: &[String]) -> String {
    commits
        .iter()
        .map(|c| short(c))
        .collect::<Vec<_>>()
        .join(" ")
}
