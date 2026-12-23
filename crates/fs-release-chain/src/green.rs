//! Pattern: Specification – decides from the runs of one commit alone whether it is green (no I/O; the step feeds it).
//!
//! Rule [NICHT-GELAUFEN-NIE-GRUEN]: only `success` is green. `skipped`, `neutral`, `cancelled` are never green; the one
//! exception is a workflow the repo profile lists by name as "not applicable", and that is printed in the evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::family::{family_states, later_family};
pub use crate::family::{FamilyState, Gate};
use crate::gh::Run;
use crate::git::short;
use crate::profile::OsFamily;
use fs_tool_sys::outcome::Stop;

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
    /// `Some(branch)`: the check of `main` after the fast-forward: only runs of EXACTLY `head` count, on whatever branch they ran
    /// (a landing is a fast-forward, so the sha is the evidence and the branch name is not: CI load paper R1; no run on main is needed,
    /// a tree-equal commit does not count); the evidence names the branch. `None`: every run of the head (or of a tree-equal commit).
    pub only_branch: Option<&'a str>,
    /// The OS families of the profile, the first first; empty when the profile names none.
    pub families: &'a [OsFamily],
    /// Land (first family only) or tag (every family).
    pub gate: Gate,
    /// The tag refs of the repo (names, from the remote): a run belongs to a tag only when its branch is one of these, never by the shape of a name.
    pub tags: &'a BTreeSet<String>,
    /// The tag being judged (empty when there is none): its own runs are never skipped (a retry).
    pub own_tag: &'a str,
}

/// One workflow with the run that counts for it.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub(crate) run: Run,
    /// The run is of another commit with the same tree.
    pub(crate) tree_equal: bool,
    /// Accepted although not `success` because the profile lists the workflow as not applicable.
    pub(crate) exempt: bool,
}

/// The proof of a green head: every line of it, ready to copy into a handover or report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    block: String,
    counted: Vec<Counted>,
    families: Vec<(String, FamilyState)>,
}

/// A run that counted as proof (the step looks into its jobs when it is not a run of the base branch).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counted {
    pub id: u64,
    pub branch: String,
    /// Accepted although not `success` because the profile lists the workflow as not applicable (no job look: nothing ran).
    pub exempt: bool,
}

impl Evidence {
    /// The copyable block (several lines).
    #[must_use]
    pub fn block(&self) -> &str {
        &self.block
    }

    /// The runs that counted.
    #[must_use]
    pub fn counted(&self) -> &[Counted] {
        &self.counted
    }

    /// The state of every OS family at this sha, in profile order (data: also written next to the run log).
    #[must_use]
    pub fn families(&self) -> &[(String, FamilyState)] {
        &self.families
    }
}

pub(crate) fn is(list: &[String], name: &str) -> bool {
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

/// Several tags at ONE sha (a layer of per-crate tags): a run that has not finished on ANOTHER tag of the repo says nothing new about the sha
/// when the same workflow already finished GREEN on a different tag at that sha, started by a push (a `workflow_dispatch` run can switch
/// gates off; a branch run is a weaker profile). The run of the tag being judged is never skipped; a failed run of another tag still blocks.
fn waits_for_other_tag(i: &Input, r: &Run) -> bool {
    i.only_branch.is_none()
        && r.head_sha == i.head
        && r.status != "completed"
        && i.tags.contains(&r.head_branch)
        && r.head_branch != i.own_tag
        && i.runs.iter().any(|o| {
            o.head_sha == i.head
                && o.workflow.eq_ignore_ascii_case(&r.workflow)
                && o.head_branch != r.head_branch
                && i.tags.contains(&o.head_branch)
                && o.event == "push"
                && o.status == "completed"
                && o.conclusion == "success"
        })
}

/// The run that counts per workflow: the newest at the head, else the newest of a tree-equal commit.
fn pick(i: &Input) -> BTreeMap<String, Line> {
    let mut best: BTreeMap<String, Line> = BTreeMap::new();
    for r in i.runs {
        if waits_for_other_tag(i, r) {
            continue;
        }
        let own = r.head_sha == i.head;
        // The check of main after a fast-forward (CI load paper R1; Advisor3 M1, the conditions of the old lint reuse job): the exact sha, a PUSH run
        // (a `workflow_dispatch` run can carry inputs that switch gates off, so it is never landing evidence; a push run is always a run of THIS repo,
        // a fork's push runs in the fork).
        // Only a run of a ref that gets the whole land set counts (Advisor4 K1): `unreviewed/**` pushes run `picture platform security` (check.yml
        // `land-profiles`), a push of main used to; any other branch (`local/main`, `cN/...`) runs quick only, so its run is no evidence.
        let reviewed_ref = i
            .only_branch
            .is_some_and(|b| r.head_branch == b || r.head_branch.starts_with("unreviewed/"));
        if i.only_branch.is_some() && (!own || r.event != "push" || !reviewed_ref) {
            continue;
        }
        // a tag counts what ran at exactly its sha: nothing carries over from another commit
        if !own && (i.gate == Gate::Tag || !i.tree_equal.contains(&r.head_sha)) {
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
        if i.only_branch.is_some() {
            let _ = write!(out, " on {}", l.run.head_branch);
        }
        if l.tree_equal {
            let _ = write!(out, " tree-equal: {} \u{2261} {}", l.run.head_sha, i.head);
        }
        if l.exempt {
            out.push_str(" not-applicable per profile");
        }
        out.push('\n');
    }
    let gate = if i.gate == Gate::Tag { "tag" } else { "land" };
    for (name, state) in family_states(i, &pick(i)) {
        let _ = writeln!(out, "family {name} {} (gate {gate})", state.word());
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
    if let Some(l) = lines
        .iter()
        .find(|l| l.run.status != "completed" && !later_family(i, &l.run.workflow))
    {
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
        return Err(Stop::halt(
            "ci-missing",
            format!(
                "a run of {what} for {} in {} (not run is never green)",
                short(i.head),
                i.slug
            ),
        ));
    }
    let families = family_states(i, &picked);
    // Backstop beside the required-runs check: a tag needs EVERY family green, whatever the profile listed as required.
    if i.gate == Gate::Tag {
        if let Some((name, state)) = families.iter().find(|(_, s)| *s != FamilyState::Green) {
            let line = format!(
                "OS family {name} is {} at {} (a tag needs every family green)",
                state.word(),
                short(i.head)
            );
            return Err(match state {
                FamilyState::Red => Stop::red(line),
                FamilyState::Pending => Stop::halt("ci-pending", line),
                _ => Stop::halt("ci-missing", line),
            });
        }
    }
    Ok(Evidence {
        block: render(i, &lines, "GREEN"),
        counted: lines
            .iter()
            .map(|l| Counted {
                id: l.run.id,
                branch: l.run.head_branch.clone(),
                exempt: l.exempt,
            })
            .collect(),
        families,
    })
}

/// The evidence block of what was seen, for any result (also halt and red).
#[must_use]
pub fn explain(i: &Input, verdict: &str) -> String {
    let picked = pick(i);
    let lines: Vec<&Line> = picked.values().collect();
    render(i, &lines, verdict)
}
