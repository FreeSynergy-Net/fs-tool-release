//! Pattern: Specification – "does this belong to a run?" asked of the facts of one repo: its `unreviewed/*` branches and the
//! heads in its verdict rows. Pure: the facts come in, the findings go out; reading them is the command's job.

use std::collections::BTreeSet;

use crate::approval::rows::Row;
use crate::observer::{Finding, OldStock};
use crate::runs::RunRecord;
use fs_tool_sys::slug;

/// The facts of one repo.
pub struct Sighting<'a> {
    /// The repo as a slug.
    pub repo: &'a str,
    /// The runs of the store (every repo; only this repo's count).
    pub runs: &'a [RunRecord],
    /// `(head, branch)` of the remote `unreviewed/*` branches.
    pub heads: &'a [(String, String)],
    /// The verdict rows (empty when no file was given).
    pub rows: &'a [Row],
    pub old: &'a OldStock,
    /// Is this head part of the base branch (landed)?
    pub landed: &'a dyn Fn(&str) -> bool,
}

/// The facts that belong to no run, sorted: branches first, then rows.
#[must_use]
pub fn findings(s: &Sighting) -> Vec<Finding> {
    let name = slug::name(s.repo);
    let mine: Vec<&RunRecord> = s
        .runs
        .iter()
        .filter(|r| r.is_for(s.repo, r.branch()))
        .collect();
    let has_run = |branch: &str| mine.iter().any(|r| r.branch() == branch);
    let mut out: Vec<Finding> = s
        .heads
        .iter()
        .filter(|(_, branch)| !has_run(branch) && !s.old.has(name, branch))
        .map(|(_, branch)| Finding::Branch(branch.clone()))
        .collect();
    out.sort_by_key(|f| format!("{f:?}"));
    let run_heads: BTreeSet<&str> = s
        .heads
        .iter()
        .filter(|(_, branch)| has_run(branch))
        .map(|(sha, _)| sha.as_str())
        .collect();
    let mut seen = BTreeSet::new();
    for row in s.rows.iter().filter(|r| r.about(name)) {
        let Some(head) = row.head() else { continue };
        if run_heads.contains(head) || (s.landed)(head) || !seen.insert(head.to_string()) {
            continue;
        }
        out.push(Finding::Row(
            head.chars().take(8).collect(),
            row.subject.clone(),
        ));
    }
    out
}
