//! Pattern: Specification – decides from the runs of one commit alone whether it is green (no I/O; the step feeds it).
//!
//! Rule [NICHT-GELAUFEN-NIE-GRUEN]: only `success` is green. `skipped`, `neutral`, `cancelled` are never green; the one
//! exception is a workflow the repo profile lists by name as "not applicable", and that is printed in the evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::gh::Run;
use crate::git::short;
use crate::outcome::Stop;

/// What the judgement needs, nothing more.
pub struct Input<'a> {
    pub slug: &'a str,
    pub head: &'a str,
    /// The newest runs of the repo (any commit, any branch).
    pub runs: &'a [Run],
    /// Commits whose tree equals the tree of `head` (the step asked git); a run of such a commit counts for the head.
    pub tree_equal: &'a BTreeSet<String>,
    /// Workflows that must exist (from `.fs/release.toml`); empty when the repo has no profile.
    pub required: &'a [String],
    /// Workflows the profile names as "not applicable" (may be `skipped` or `neutral`).
    pub not_applicable: &'a [String],
    /// True when there is no `.fs/release.toml` and the standard rule applies.
    pub defaulted: bool,
    /// `Some(branch)`: only runs ON that branch for exactly `head` count (the check of `main` after the fast-forward); the
    /// evidence then says so. `None`: every run of the head (or of a tree-equal commit).
    pub only_branch: Option<&'a str>,
}

/// One workflow with the run that counts for it.
#[derive(Debug, Clone)]
struct Line {
    run: Run,
    /// The run is of another commit with the same tree.
    tree_equal: bool,
    /// Accepted although not `success` because the profile lists the workflow as not applicable.
    exempt: bool,
}

/// The proof of a green head: every line of it, ready to copy into a handover or report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    block: String,
}

impl Evidence {
    /// The copyable block (several lines).
    #[must_use]
    pub fn block(&self) -> &str {
        &self.block
    }
}

fn is(list: &[String], name: &str) -> bool {
    list.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// What a run says: its conclusion, or its status while it has none.
fn word(r: &Run) -> &str {
    if r.status == "completed" {
        &r.conclusion
    } else {
        &r.status
    }
}

/// The run that counts per workflow: the newest at the head, else the newest of a tree-equal commit.
fn pick(i: &Input) -> BTreeMap<String, Line> {
    let mut best: BTreeMap<String, Line> = BTreeMap::new();
    for r in i.runs {
        let own = r.head_sha == i.head;
        if i.only_branch.is_some_and(|b| r.head_branch != b || !own) {
            continue;
        }
        if !own && !i.tree_equal.contains(&r.head_sha) {
            continue;
        }
        let line = Line {
            run: r.clone(),
            tree_equal: !own,
            exempt: is(i.not_applicable, &r.workflow)
                && !is(i.required, &r.workflow)
                && matches!(r.conclusion.as_str(), "skipped" | "neutral"),
        };
        let rank = |l: &Line| (!l.tree_equal, l.run.id);
        let key = r.workflow.to_lowercase();
        if best.get(&key).is_none_or(|old| rank(&line) > rank(old)) {
            best.insert(key, line);
        }
    }
    best
}

fn render(i: &Input, lines: &[&Line], verdict: &str) -> String {
    let profile = if i.defaulted {
        ".fs/release.toml missing: standard rule (every run at the head must be green, at least one)"
    } else {
        ".fs/release.toml"
    };
    let name = i.only_branch.map_or_else(
        || "all-green".to_string(),
        |b| format!("all-green-main ({b})"),
    );
    let mut out = format!(
        "{name} {verdict}: {} head {}\nprofile: {profile}\n",
        i.slug, i.head
    );
    for l in lines {
        let _ = write!(
            out,
            "run #{} {} {} sha {}",
            l.run.id,
            l.run.workflow,
            word(&l.run),
            l.run.head_sha
        );
        if l.tree_equal {
            let _ = write!(out, " tree-equal: {} \u{2261} {}", l.run.head_sha, i.head);
        }
        if l.exempt {
            out.push_str(" not-applicable per profile");
        }
        out.push('\n');
    }
    out
}

/// Judges the head.
///
/// # Errors
/// [`Stop::Red`] when a run is not `success` (and not exempt); [`Stop::Halt`] `ci-pending` when a run has not finished,
/// `ci-missing` when nothing (or a required workflow) ran at the head. For the evidence of a stop use [`explain`].
pub fn judge(i: &Input) -> Result<Evidence, Stop> {
    let picked = pick(i);
    let lines: Vec<&Line> = picked.values().collect();
    if let Some(l) = lines
        .iter()
        .find(|l| l.run.status == "completed" && l.run.conclusion != "success" && !l.exempt)
    {
        return Err(Stop::red(format!(
            "{} #{} is {} at {} (not run is never green)",
            l.run.workflow,
            l.run.id,
            word(&l.run),
            short(&l.run.head_sha)
        )));
    }
    if let Some(l) = lines.iter().find(|l| l.run.status != "completed") {
        return Err(Stop::halt(
            "ci-pending",
            format!(
                "{} #{} to finish (then all-green again)",
                l.run.workflow, l.run.id
            ),
        ));
    }
    let missing = i
        .required
        .iter()
        .find(|n| !picked.contains_key(&n.to_lowercase()));
    if lines.is_empty() || missing.is_some() {
        let what = missing.map_or("any workflow", String::as_str);
        // runs of exactly this head exist, but on other branches: say so, it is the usual reason after a fast-forward (the main runs are not there yet)
        let elsewhere: Vec<String> = i
            .only_branch
            .map(|b| {
                i.runs
                    .iter()
                    .filter(|r| r.head_sha == i.head && r.head_branch != b)
                    .map(|r| format!("#{} {} on {}", r.id, r.workflow, r.head_branch))
                    .collect()
            })
            .unwrap_or_default();
        let hint = if elsewhere.is_empty() {
            String::new()
        } else {
            format!("; this head has runs only on other branches ({}), the runs on {} start after the push", elsewhere.join(", "), i.only_branch.unwrap_or("the base"))
        };
        return Err(Stop::halt(
            "ci-missing",
            format!(
                "a run of {what} for {} in {} (not run is never green){hint}",
                short(i.head),
                i.slug
            ),
        ));
    }
    Ok(Evidence {
        block: render(i, &lines, "GREEN"),
    })
}

/// The evidence block of what was seen, for any result (also halt and red).
#[must_use]
pub fn explain(i: &Input, verdict: &str) -> String {
    let picked = pick(i);
    let lines: Vec<&Line> = picked.values().collect();
    render(i, &lines, verdict)
}
