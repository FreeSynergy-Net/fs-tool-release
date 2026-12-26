//! Pattern: Specification – the decision for ONE candidate head: every check is a hard stop, in this order, and nothing but a head that passes all of them is ready to land. Pure over the facts
//! the caller gathered, so every stop has a row both ways.

use super::candidates::Candidate;
use super::go::{Action, Go};
use super::limit::room;

/// The ref updates one landing makes: the push of the branch and the ff of `main`.
pub const UPDATES_PER_LANDING: u32 = 2;

/// What the caller read from the world for one candidate.
#[derive(Debug, Clone)]
pub struct Facts {
    /// The sha the worktree of the head is at right now.
    pub worktree_head: Option<String>,
    /// `main` of the remote right now (full sha).
    pub remote_main: Option<String>,
    /// True when `remote_main` is an ancestor of the head: the landing is a pure fast-forward.
    pub is_ff: bool,
    /// The identity check says the commits carry the project identity.
    pub identity_ok: bool,
    /// Rows demanded by the class and the words of the class.
    pub rows_needed: u32,
    pub class_note: String,
    /// Ref updates of the repo today (the larger of events and own log), and the limit.
    pub used_today: usize,
    pub limit: u32,
    /// Every CI run of the exact head is green.
    pub ci_green: bool,
    /// What the CI check said when it did not pass (for the stop line).
    pub ci_note: String,
    /// Now, seconds since the epoch.
    pub now: i64,
}

/// What auto-push does with a candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Everything holds: the landing may start.
    Ready,
    /// A hard stop: the step that stopped it and the words.
    Stop { step: &'static str, why: String },
}

fn stop(step: &'static str, why: impl Into<String>) -> Decision {
    Decision::Stop {
        step,
        why: why.into(),
    }
}

/// The checks that need no look at the world (they run first, so a stopped head costs no git and no GitHub call): the go and the conditions of the row.
#[must_use]
pub fn pre(c: &Candidate, go: &Go, now: i64) -> Option<Decision> {
    for (action, name) in [(Action::Push, "push"), (Action::Ff, "ff")] {
        if !go.permits(&c.repo, action, now) {
            return Some(stop(
                "go",
                format!("no go in force for {} with the box `{name}` ticked", c.repo),
            ));
        }
    }
    if !c.refused_by.is_empty() {
        return Some(stop(
            "rows-found",
            format!(
                "a standing NO or NOT YET on the exact sha from advisor(s) {:?}",
                c.refused_by
            ),
        ));
    }
    match crate::frozen_repos::FrozenRepos::shipped() {
        Ok(list) if list.find(&c.repo).is_none() => {}
        Ok(_) => {
            return Some(stop(
                "frozen",
                format!(
                    "{} is a frozen repo: only a person lands a head there",
                    c.repo
                ),
            ))
        }
        Err(e) => {
            return Some(stop(
                "frozen",
                format!("the frozen list cannot be read, so nothing lands: {e}"),
            ))
        }
    }
    if !c.conditions.is_empty() {
        return Some(stop(
            "rows-found",
            format!(
                "the row carries a condition a person decides: {}",
                c.conditions.join(" | ")
            ),
        ));
    }
    None
}

/// Decides one candidate. The order: go, rows-found, the exact head, the pure ff, identity, the day limit, green CI.
#[must_use]
pub fn decide(c: &Candidate, f: &Facts, go: &Go) -> Decision {
    if let Some(stopped) = pre(c, go, f.now) {
        return stopped;
    }
    let have = c.advisors.len();
    if have < f.rows_needed as usize {
        return stop(
            "rows-found",
            format!(
                "{have} of {} rows from different advisors on the exact sha ({})",
                f.rows_needed, f.class_note
            ),
        );
    }
    match f.worktree_head.as_deref() {
        Some(h) if h == c.head => {}
        other => {
            return stop(
                "head",
                format!(
                    "the worktree is at {} and the rows name {}",
                    other.unwrap_or("nothing"),
                    c.head
                ),
            )
        }
    }
    if f.remote_main.is_none() || !f.is_ff {
        return stop(
            "head-ff",
            "main of the remote is not an ancestor of the head: not a pure fast-forward",
        );
    }
    if !f.identity_ok {
        return stop(
            "identity",
            "a commit of the head does not carry the project identity",
        );
    }
    if let Err(why) = room(f.used_today, f.limit, UPDATES_PER_LANDING) {
        return stop("push-day-limit", why);
    }
    if !f.ci_green {
        return stop(
            "all-green",
            format!(
                "not every CI run of the exact head is green (yet): {}",
                f.ci_note
            ),
        );
    }
    Decision::Ready
}
