//! Pattern: Specification – the rows that may create the FIRST `main` of a repo: the trust root of a repo is never one row. Two rows of two DIFFERENT advisors on the exact head,
//! each a verdict cell that STARTS with `YES to create main` (`YES to create main at exactly this sha`); a plain "YES land ff" row can never create a branch.

use std::collections::{BTreeMap, BTreeSet};

use super::rows::{Row, Says};

/// The advisors (their numbers) whose LAST row on this root says YES to create `main` of `repo` at exactly `head`. A later refusal or withdrawal of the same
/// advisor cancels the YES; a row that names no advisor, or more than one, counts for nobody (an unreadable refusal of a head blocks it altogether).
#[must_use]
pub fn advisors(rows: &[Row], repo: &str, head: &str) -> BTreeSet<String> {
    advisors_saying(rows, repo, head, &|r| {
        r.verdict
            .to_ascii_lowercase()
            .starts_with("yes to create main")
    })
}

/// The same count for any kind of YES: `says_yes` picks the verdict cells that count (the landing reads `YES to land ff`, the first `main` reads `YES to create main`).
#[must_use]
pub fn advisors_saying(
    rows: &[Row],
    repo: &str,
    head: &str,
    says_yes: &dyn Fn(&Row) -> bool,
) -> BTreeSet<String> {
    let mut last: BTreeMap<String, bool> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.about(repo)) {
        let on_head = r.head() == Some(head);
        let withdraws = r.withdraws(head);
        if !on_head && !withdraws {
            continue;
        }
        let yes = on_head && !withdraws && r.says(head) == Says::Yes && says_yes(r);
        let refusal = withdraws || (on_head && r.says(head) == Says::No);
        if !yes && !refusal {
            continue;
        }
        match advisor_of(r) {
            Some(n) => {
                last.insert(n, yes);
            }
            None if refusal => return BTreeSet::new(),
            None => {}
        }
    }
    last.into_iter()
        .filter(|(_, yes)| *yes)
        .map(|(n, _)| n)
        .collect()
}

/// True when two different advisors said YES to create `main` at exactly `head`.
#[must_use]
pub fn allowed(rows: &[Row], repo: &str, head: &str) -> bool {
    advisors(rows, repo, head).len() >= 2
}

/// The ONE advisor a row names, as its number: the marker `[by AdvisorN]` that starts cell 4 FIRST (the row shape all advisors agreed; a verdict that mentions another advisor, like "second
/// row beside Advisor1", then counts for its author), and only without a marker the subject and verdict cell (`advisor 3`, `Advisor3`); a row naming two different advisors names none.
#[must_use]
pub fn advisor_of(row: &Row) -> Option<String> {
    if let Some(n) = row.marker() {
        return Some(n);
    }
    let text = format!("{} {}", row.subject, row.verdict).to_ascii_lowercase();
    let mut found = BTreeSet::new();
    for (at, _) in text.match_indices("advisor") {
        let digits: String = text[at + "advisor".len()..]
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if !digits.is_empty() {
            found.insert(digits);
        }
    }
    (found.len() == 1)
        .then(|| found.into_iter().next())
        .flatten()
}
