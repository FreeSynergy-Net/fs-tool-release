//! Helpers of the verdict-row tests: a branch with a few commits and a table shaped like the reviewers' one.

#![allow(dead_code)]

use std::fs;

use fs_release_chain::approval::{verify, verify_publish, Ack, Approved, ROWS_KIND};
use fs_release_chain::meta::Reach;
use fs_release_chain::outcome::Stop;
use fs_release_chain::{Ctx, Timing};

use crate::support::{git, World};

const TABLE: &str =
    "# Verdicts\n\n| repo | sha (branch) | verdict | what was read |\n|---|---|---|---|\n";

/// Adds one commit to the branch and returns its sha.
pub fn commit(w: &World, message: &str) -> String {
    git(
        &w.work(),
        &["commit", "--quiet", "--allow-empty", "-m", message],
    );
    w.head()
}

pub fn main_sha(w: &World) -> String {
    git(&w.work(), &["rev-parse", "origin/main"])
}

/// A row as the reviewers write it; the subject holds the word "on" and the last cell an escaped pipe.
pub fn row(repo: &str, head: &str, base: &str, count: usize, verdict: &str) -> String {
    format!(
        "| {repo} job on K1 (lane 6; reviewer, 16.12.) | {head} (unreviewed/x; {count} commits on {base}: {}) | {verdict} | read: the diff on main, `box\\|segment` |\n",
        &head[..8]
    )
}

pub fn write(w: &World, rows: &[String]) {
    fs::write(
        w.root().join("verdict.md"),
        format!("{TABLE}{}", rows.concat()),
    )
    .unwrap();
}

/// Judges the head as the `approval` step (`publishing` = None) or before a publishing command.
pub fn judge(w: &World, publishing: Option<&str>, acks: &[&str]) -> Result<Approved, Stop> {
    let r = w.runner();
    let mut target = w.target();
    target.run_id = None;
    let mut ctx = Ctx::new(target, Reach::Local, Timing::standard(), &r, &w.clock);
    ctx.verdict_kind = ROWS_KIND.to_string();
    ctx.acks = acks.iter().map(|a| Ack::parse(a).unwrap()).collect();
    match publishing {
        Some(command) => verify_publish(&ctx, &w.head(), command),
        None => verify(&ctx, &w.head()),
    }
}

/// The line of a refusal (`halt <reason> <needs>` or the red line).
pub fn refusal(r: Result<Approved, Stop>) -> String {
    match r {
        Ok(a) => panic!("approved: {a:?}"),
        Err(Stop::Halt { reason, needs }) => format!("halt {reason} {needs}"),
        Err(Stop::Red { line }) => line,
    }
}
