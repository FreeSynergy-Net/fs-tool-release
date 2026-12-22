//! Pattern: Specification – the rows that may create the FIRST `main` of a repo: the trust root of a repo is never one row. Two rows of two DIFFERENT advisors on the exact head,
//! each a YES whose verdict cell says "create main" (`YES to create main at exactly this sha`); a plain "YES land ff" row can never create a branch.

use std::collections::BTreeSet;

use super::rows::{Row, Says};

/// The advisors (their numbers) whose rows say YES to create `main` of `repo` at exactly `head`.
#[must_use]
pub fn advisors(rows: &[Row], repo: &str, head: &str) -> BTreeSet<String> {
    rows.iter()
        .filter(|r| r.about(repo) && r.head() == Some(head) && r.says(head) == Says::Yes)
        .filter(|r| r.verdict.to_ascii_lowercase().contains("create main"))
        .filter_map(|r| advisor_of(&r.subject))
        .collect()
}

/// True when two different advisors said YES to create `main` at exactly `head`.
#[must_use]
pub fn allowed(rows: &[Row], repo: &str, head: &str) -> bool {
    advisors(rows, repo, head).len() >= 2
}

/// The advisor a row's subject names (`advisor 3`, `Advisor3`, `A3`), as its number; the first one named.
fn advisor_of(subject: &str) -> Option<String> {
    let low = subject.to_ascii_lowercase();
    let at = low.find("advisor")?;
    let digits: String = low[at + "advisor".len()..]
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then_some(digits)
}
