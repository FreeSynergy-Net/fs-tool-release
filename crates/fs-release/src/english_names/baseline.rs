//! Pattern: Specification – the baseline is the list of German names that are still allowed; it may only shrink (a new name or a stale entry is a finding).

use std::collections::{BTreeMap, BTreeSet};

use super::kinds::all_kinds;
use super::words::{data_lines, split2};

/// One German name of one kind (a line of the baseline: `kind<TAB>name`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Entry {
    pub(crate) kind: String,
    pub(crate) name: String,
}

impl Entry {
    #[must_use]
    pub(crate) fn line(&self) -> String {
        format!("{}\t{}", self.kind, self.name)
    }
}

/// One red finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding(pub String);

/// The result of one run: the German names now present (with a place each) and the findings against the baseline.
#[derive(Debug)]
pub struct Report {
    pub(crate) current: BTreeMap<Entry, String>,
    pub findings: Vec<Finding>,
}

/// Parse the baseline text.
///
/// # Errors
/// A line without `kind<TAB>name`.
pub(crate) fn parse(text: &str) -> Result<Vec<Entry>, String> {
    data_lines(text)
        .map(|(i, l)| {
            let (kind, name) =
                split2(l).ok_or_else(|| format!("baseline line {i}: need `kind<TAB>name`"))?;
            Ok(Entry {
                kind: kind.to_string(),
                name: name.to_string(),
            })
        })
        .collect()
}

/// Compare the German names now present with the baseline.
pub(crate) fn compare(
    current: &BTreeMap<Entry, String>,
    baseline_text: &str,
) -> Result<Vec<Finding>, String> {
    let listed = parse(baseline_text)?;
    let mut findings = Vec::new();
    let mut sorted = listed.clone();
    sorted.sort();
    sorted.dedup();
    if sorted != listed {
        findings.push(Finding("baseline is not sorted or has duplicates (regenerate with --write-baseline only when names were removed)".into()));
    }
    let listed: BTreeSet<Entry> = listed.into_iter().collect();
    for (e, place) in current {
        if !listed.contains(e) {
            findings.push(Finding(format!(
                "new German name ({}) `{}` at {place}: use an English name",
                e.kind, e.name
            )));
        }
    }
    for e in &listed {
        if !current.contains_key(e) {
            findings.push(Finding(format!(
                "baseline entry ({}) `{}` is gone or no longer German: remove it from the baseline",
                e.kind, e.name
            )));
        }
    }
    Ok(findings)
}

/// The baseline text for the names now present (sorted, one per line).
#[must_use]
pub(crate) fn render(current: &BTreeMap<Entry, String>) -> String {
    let kinds: Vec<&str> = all_kinds().iter().map(|k| k.label()).collect();
    let mut s = format!("# kinds: {}\n", kinds.join(" "));
    s.push_str("# German names that still exist (gate `english-names`). The list may only shrink: a new German name is red, an entry that is gone must be removed.\n# Regenerate (only after removing names): fs-release check-english-names . --write-baseline\n# kind<TAB>name, sorted.\n");
    for e in current.keys() {
        s.push_str(&e.line());
        s.push('\n');
    }
    s
}

/// The kinds the baseline declares (`# kinds: a b c` line); a kind that is not declared is new, and its first entries may enter the list once.
#[must_use]
pub fn declared_kinds(text: &str) -> Vec<String> {
    text.lines()
        .find_map(|l| l.strip_prefix("# kinds:"))
        .map(|k| k.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}
