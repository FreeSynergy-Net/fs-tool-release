//! Pattern: Specification – the REBASE CARRY: a head that is the same work as a rowed head, rebased on a newer `main`, inherits the standing
//! YES of the old head. The machine line `rebase-carry: <old> -> <new>, range-diff =, CI <run id>` in the rows file only NAMES the claim; the
//! tool judges it itself, from git and from the rows, and refuses on any doubt.
//!
//! What it checks: the old head has a standing row that says "land ff, no tag" (no condition, no tag grant); no later row of the repo takes
//! it back or makes it conditional; the old range (`N commits on <base>` of that row) and the new range (`main..new`) are the same commits by
//! `git range-diff` (every pair `=`); the old base is an ancestor of `main`, and every commit that landed in between has its own row; the new
//! range is not of the class "security" under the data of the new base; the line names a CI run.

use fs_tool_sys::outcome::Stop;

use crate::approval::advisor_rows::standing;
use crate::approval::carry_class::class_of;
use crate::approval::covered::{git_out, list, open_after_rows, shorts};
use crate::approval::rows::{Row, Says};
use crate::ctx::Ctx;
use crate::git::{self, short};
use fs_tool_review_depth::Class;

/// The prefix of the machine line.
const PREFIX: &str = "rebase-carry:";

/// One machine line, read (not yet believed).
#[derive(Debug, PartialEq, Eq)]
pub struct Line {
    pub old: String,
    pub new: String,
    /// The id of the CI run at the new head; `None` when the line names none or something that is no number.
    pub run: Option<String>,
}

/// The machine lines of a rows file, in file order.
#[must_use]
pub fn lines(text: &str) -> Vec<Line> {
    text.lines().filter_map(parse).collect()
}

fn parse(line: &str) -> Option<Line> {
    let rest = line.trim().strip_prefix(PREFIX)?;
    let (old, rest) = rest.split_once("->")?;
    let mut parts = rest.split(',').map(str::trim);
    let new = parts.next()?;
    let run = parts
        .find_map(|p| p.strip_prefix("CI "))
        .map(str::trim)
        .filter(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string);
    Some(Line {
        old: old.trim().to_string(),
        new: new.to_string(),
        run,
    })
}

/// A carry that stood the test: the commits of the new head it covers.
#[derive(Debug)]
pub struct Carried {
    pub old: String,
    pub run: String,
    pub commits: Vec<String>,
}

fn refuse(why: impl std::fmt::Display) -> Stop {
    Stop::red(format!("carry-refused: {why}"))
}

/// The plain verdicts that may carry, lower case (the advisors' two written forms of "land ff, no tag").
const PLAIN: [&str; 2] = [
    "yes to land ff at exactly this head on green branch ci, no tag",
    "yes to land ff, no tag, on fully green ci at exactly this head",
];

/// Words that make a row conditional or name the security class; they stop a carry in the verdict and in the notes.
const DOUBT: [&str; 9] = [
    "security",
    "after",
    "once",
    "condition",
    "conditions",
    "conditional",
    "must",
    "musts",
    "tag",
];

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// A WHITELIST: the verdict is exactly one of the plain forms, with at most one class word in brackets that is not "security"; the notes hold no word of doubt
/// (also not "lands with", "not yet").
fn inheritable(row: &Row) -> bool {
    let low = row.verdict.to_ascii_lowercase();
    let plain = match low.split_once(" (") {
        Some((head, class)) => {
            let word = class.strip_suffix(" class)").unwrap_or("-");
            (word.chars().all(|c| c.is_ascii_alphabetic()) && word != "security").then_some(head)
        }
        None => Some(low.as_str()),
    };
    if !plain.is_some_and(|p| PLAIN.contains(&p.trim())) {
        return false;
    }
    let notes = row.notes().unwrap_or("").to_ascii_lowercase();
    let seen = words(&notes);
    !(DOUBT.iter().any(|d| seen.iter().any(|w| w == d))
        || notes.contains("lands with")
        || notes.contains("not yet"))
}

/// A row after `at` that takes the old head back or makes the repo conditional.
fn later_doubt(rows: &[Row], at: usize, repo: &str, old: &str) -> bool {
    rows[at + 1..].iter().filter(|r| r.about(repo)).any(|r| {
        let low = r.verdict.to_ascii_lowercase();
        r.withdraws(old)
            || r.says(old) == Says::No
            || low.contains("not yet")
            || low.contains("condition")
    })
}

/// A commit of the range changes a file git sees as binary (`-<TAB>-<TAB>` in the numstat).
fn has_binary(ctx: &Ctx, range: &str) -> Result<bool, Stop> {
    let stat = git_out(
        ctx,
        &["log", "--numstat", "--format=", "--no-ext-diff", range],
    )?;
    Ok(stat.lines().any(|l| l.starts_with("-\t-\t")))
}

/// `git range-diff` of the two ranges: every line is a pair marked `=`, and there are `count` of them.
fn all_equal(ctx: &Ctx, old: (&str, &str), new: (&str, &str), count: usize) -> Result<bool, Stop> {
    let (a, b) = (
        format!("{}..{}", old.0, old.1),
        format!("{}..{}", new.0, new.1),
    );
    let out = git_out(ctx, &["range-diff", "--no-color", "--no-notes", &a, &b])?;
    let marks: Vec<Option<&str>> = out
        .lines()
        .filter(|l| !l.starts_with(char::is_whitespace))
        .map(|l| l.split_whitespace().nth(2))
        .collect();
    Ok(marks.len() == count && marks.iter().all(|m| *m == Some("=")))
}

/// Judges the carry of `head`: `Ok(None)` when no machine line names it, `Ok(Some(..))` when the carry stands, a refusal otherwise.
///
/// # Errors
/// [`Stop::Red`] `carry-refused: ..` when a line names the head and any check fails.
pub fn inherit(
    ctx: &Ctx,
    rows: &[Row],
    text: &str,
    repo: &str,
    head: &str,
) -> Result<Option<Carried>, Stop> {
    let Some(line) = lines(text).into_iter().rfind(|l| l.new == head) else {
        return Ok(None);
    };
    let Some(run) = line.run else {
        return Err(refuse("the line names no CI run (a number after `CI `)"));
    };
    let old = line.old;
    let row = standing(rows, repo, &old)
        .map_err(|_| refuse(format!("{} has no standing YES row of {repo}", short(&old))))?;
    if !inheritable(row) {
        return Err(refuse(format!("the row of {} is not a plain `YES to land ff, no tag` (a tag grant or a condition does not carry)", short(&old))));
    }
    let at = rows.iter().rposition(|r| std::ptr::eq(r, row)).unwrap_or(0);
    if later_doubt(rows, at, repo, &old) {
        return Err(refuse(
            "a later row of the repo takes the old head back or is conditional",
        ));
    }
    let dir = &ctx.target.repo_dir;
    let Some((count, old_base)) = row.range() else {
        return Err(refuse("the old row names no `N commits on <base>` range"));
    };
    let old_base = git::rev(ctx, dir, &format!("{old_base}^{{commit}}"))?;
    let t = &ctx.target;
    let Some(main) = git::remote_branch(ctx, dir, &t.base)? else {
        return Err(refuse(format!("{} is not on the remote", t.base)));
    };
    git::fetch(ctx, dir, &t.base)?;
    if !git::is_ancestor(ctx, dir, &old_base, &old)?
        || !git::is_ancestor(ctx, dir, &old_base, &main)?
    {
        return Err(refuse(
            "the old base is no ancestor of the old head and of main",
        ));
    }
    if !git::is_ancestor(ctx, dir, &main, head)? || main == head {
        return Err(refuse("the new head is not on top of the current main"));
    }
    for range in [format!("{old_base}..{old}"), format!("{main}..{head}")] {
        if !git_out(ctx, &["rev-list", "--merges", &range])?.is_empty() {
            return Err(refuse(format!(
                "{range} holds a merge commit (range-diff leaves merges out)"
            )));
        }
        if has_binary(ctx, &range)? {
            return Err(refuse(format!(
                "{range} changes a binary file (range-diff cannot compare its content)"
            )));
        }
    }
    if list(ctx, &format!("{main}..{head}"))?.len() != count {
        return Err(refuse(
            "the new range holds another number of commits than the old row says",
        ));
    }
    if list(ctx, &format!("{old_base}..{old}"))?.len() != count {
        return Err(refuse("git does not count the commits the old row says"));
    }
    if !all_equal(ctx, (&old_base, &old), (&main, head), count)? {
        return Err(refuse(
            "range-diff: not every commit is the same (`=`), or the counts differ",
        ));
    }
    let between = open_after_rows(ctx, rows, repo, list(ctx, &format!("{old_base}..{main}"))?);
    if !between.is_empty() {
        return Err(refuse(format!(
            "commits on main since the old base have no row: {}",
            shorts(&between)
        )));
    }
    if class_of(ctx, &main, head)? == Class::Security {
        return Err(refuse(
            "the class of the head under the new base is security: two advisors read it again",
        ));
    }
    Ok(Some(Carried {
        old,
        run,
        commits: list(ctx, &format!("{main}..{head}"))?,
    }))
}
