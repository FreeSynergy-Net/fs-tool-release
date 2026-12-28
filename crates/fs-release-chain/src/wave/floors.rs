//! Pattern: Specification – the floors of a wave file in code: what a file must satisfy before anything reads it. Every finding is a line a person reads.

use std::collections::{BTreeMap, BTreeSet};

use crate::wave::model::{State, Wave, KINDS, REASONS};

fn full_sha(s: &str) -> bool {
    s.len() == 40
        && s.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// `YYYY-MM-DD`.
fn date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn meta(w: &Wave, out: &mut Vec<String>) {
    let m = &w.wave;
    if m.name.trim().is_empty() || m.org.trim().is_empty() || m.rollback.trim().is_empty() {
        out.push("wave: name, org and rollback must not be empty".into());
    }
    if !full_sha(&m.tool_sha) {
        out.push("wave: tool-sha is not a full lower-case sha".into());
    }
    if m.made_at.trim().is_empty() {
        out.push("wave: made-at is empty".into());
    }
    if m.freeze {
        match (m.freeze_start.as_deref(), m.freeze_latest_end.as_deref()) {
            (Some(a), Some(b)) if date(a) && date(b) && a <= b => {}
            _ => out.push("wave: a freeze needs freeze-start and freeze-latest-end as dates, start not after end".into()),
        }
    }
    if usize::try_from(m.repos_in_org) != Ok(w.repo.len()) {
        out.push(format!(
            "wave: repos-in-org is {} but {} repos are listed",
            m.repos_in_org,
            w.repo.len()
        ));
    }
    let with = w.repo.iter().filter(|r| r.manifest || r.lock).count();
    if usize::try_from(m.repos_listed) != Ok(with) {
        out.push(format!(
            "wave: repos-listed is {} but {with} repos have a manifest or a lock",
            m.repos_listed
        ));
    }
}

fn strings(w: &Wave, out: &mut Vec<String>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for s in &w.string {
        if !names.insert(s.name.clone()) {
            out.push(format!("string {}: listed twice", s.name));
        }
        if s.pattern.is_empty() || s.name.trim().is_empty() {
            out.push(format!(
                "string {:?}: name and pattern must not be empty",
                s.name
            ));
        }
        if !KINDS.contains(&s.kind.as_str()) {
            out.push(format!(
                "string {}: kind {} is not in the closed list",
                s.name, s.kind
            ));
        }
        if s.paths.is_empty() {
            out.push(format!(
                "string {}: no paths (they group the report)",
                s.name
            ));
        }
    }
    names
}

fn repos(w: &Wave, names: &BTreeSet<String>, out: &mut Vec<String>) {
    let mut seen = BTreeSet::new();
    let mut sums: BTreeMap<&str, u64> = names.iter().map(|n| (n.as_str(), 0)).collect();
    for r in &w.repo {
        let who = &r.name;
        if !seen.insert(who.clone()) {
            out.push(format!("repo {who}: listed twice"));
        }
        if !full_sha(&r.main_sha) {
            out.push(format!("repo {who}: main-sha is not a full lower-case sha"));
        }
        if !["public", "private", "internal"].contains(&r.visibility.as_str()) {
            out.push(format!(
                "repo {who}: visibility {} is unknown",
                r.visibility
            ));
        }
        let keys: BTreeSet<&String> = r.counts.keys().collect();
        if keys != names.iter().collect::<BTreeSet<_>>() {
            out.push(format!(
                "repo {who}: counts must hold exactly the strings of the wave"
            ));
        }
        for (k, v) in &r.counts {
            if let Some(sum) = sums.get_mut(k.as_str()) {
                *sum += v;
            }
        }
        reason(
            r.state,
            r.reason.as_deref(),
            (r.manifest || r.lock, r.archived),
            who,
            out,
        );
    }
    for (name, sum) in sums {
        if w.totals.get(name) != Some(&sum) {
            out.push(format!(
                "totals: {name} is {:?} but the repos add up to {sum}",
                w.totals.get(name)
            ));
        }
    }
    for k in w.totals.keys().filter(|k| !names.contains(*k)) {
        out.push(format!("totals: {k} is no string of the wave"));
    }
}

/// The state and its reason against the facts: a reason is required for a repo that is not switched, comes from the closed list, and must agree with the facts.
fn reason(
    state: State,
    reason: Option<&str>,
    facts: (bool, bool),
    who: &str,
    out: &mut Vec<String>,
) {
    let (has_cargo, archived) = facts;
    match (state, reason) {
        (State::Switch, Some(_)) => {
            out.push(format!("repo {who}: a repo that is switched has no reason"));
        }
        (State::Switch, None) if !has_cargo => out.push(format!(
            "repo {who}: switched but no manifest or lock on main"
        )),
        (State::Switch, None) if archived => out.push(format!(
            "repo {who}: an archived repo is not switched (legacy-archived)"
        )),
        (State::NotSwitched, None) => {
            out.push(format!("repo {who}: not switched without a reason"));
        }
        (State::NotSwitched, Some(r)) if !REASONS.contains(&r) => {
            out.push(format!("repo {who}: reason {r} is not in the closed list"));
        }
        (State::NotSwitched, Some("no-manifest")) if has_cargo => out.push(format!(
            "repo {who}: no-manifest but a manifest or lock stands on main"
        )),
        (State::NotSwitched, Some("legacy-archived")) if !archived => out.push(format!(
            "repo {who}: legacy-archived but the repo is not archived"
        )),
        _ => {}
    }
}

/// Every finding of a parsed wave file; empty when the file may be used.
#[must_use]
pub fn findings(w: &Wave) -> Vec<String> {
    let mut out = Vec::new();
    meta(w, &mut out);
    let names = strings(w, &mut out);
    repos(w, &names, &mut out);
    out
}
