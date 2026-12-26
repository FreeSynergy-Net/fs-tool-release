//! Pattern: Specification – which head of a repo the verdict file puts up for landing: the NEWEST head with a standing `YES to land ff`, the advisors who said it on that exact sha, where
//! the head lives (branch and worktree from the sha cell), and the conditions the rows name in words. A condition in words is never decided by the machine: it is a stop for a person.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::approval::create_main::advisors_saying;
use crate::approval::rows::{Row, Says};

/// Words in a landing row that put a condition on it or hold it back; a row with one of them is not landed by the machine.
const CONDITION_WORDS: [&str; 8] = [
    "once ",
    "only after",
    "lands only",
    "held",
    "not for a push",
    "unless",
    "after the ",
    "waits for",
];

/// One head put up for landing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The repo, without owner.
    pub repo: String,
    /// The full sha every row names.
    pub head: String,
    /// The base the rows say the head is on (`N commits on <base>`).
    pub base: Option<String>,
    /// The branch the sha cell names, and its worktree.
    pub branch: Option<String>,
    pub dir: Option<PathBuf>,
    /// The advisors (numbers) whose last row on this head says `YES to land ff`.
    pub advisors: BTreeSet<String>,
    /// The verdict texts that carry a condition word, for the stop line.
    pub conditions: Vec<String>,
}

/// True for a verdict cell that grants the LANDING (never a collect, a tag or a content-only YES).
#[must_use]
pub fn grants_landing(row: &Row) -> bool {
    row.verdict
        .to_ascii_lowercase()
        .starts_with("yes to land ff")
}

/// `(branch, directory)` of `(<branch> in <dir>, local, ...)` in a sha cell.
fn place(sha_cell: &str) -> (Option<String>, Option<PathBuf>) {
    let Some(open) = sha_cell.find('(') else {
        return (None, None);
    };
    let inner = &sha_cell[open + 1..];
    let Some((branch, rest)) = inner.split_once(" in ") else {
        return (None, None);
    };
    let dir: String = rest
        .chars()
        .take_while(|c| !matches!(c, ',' | ';' | ')'))
        .collect();
    let (branch, dir) = (branch.trim(), dir.trim());
    (
        (!branch.is_empty() && !branch.contains(' ')).then(|| branch.to_string()),
        dir.starts_with('/').then(|| PathBuf::from(dir)),
    )
}

/// The repo name a row is about: the first word of its subject cell.
fn repo_of(row: &Row) -> Option<&str> {
    row.subject.split_whitespace().next()
}

/// The newest rowed head per repo, in the order the repos first appear in the file.
#[must_use]
pub fn newest_per_repo(rows: &[Row]) -> Vec<Candidate> {
    let mut repos: Vec<&str> = Vec::new();
    for r in rows.iter().filter(|r| grants_landing(r)) {
        if let Some(name) = repo_of(r) {
            if !repos.contains(&name) {
                repos.push(name);
            }
        }
    }
    repos
        .into_iter()
        .filter_map(|repo| one(rows, repo))
        .collect()
}

fn one(rows: &[Row], repo: &str) -> Option<Candidate> {
    let at = rows.iter().rposition(|r| {
        grants_landing(r)
            && repo_of(r) == Some(repo)
            && r.head().is_some_and(|h| r.says(h) == Says::Yes)
    })?;
    let head = rows[at].head()?.to_string();
    let advisors = advisors_saying(rows, repo, &head, &grants_landing);
    let on_head = || {
        rows.iter().filter(|r| {
            repo_of(r) == Some(repo) && r.head() == Some(head.as_str()) && grants_landing(r)
        })
    };
    let conditions = on_head()
        .filter(|r| {
            let low = r.verdict.to_ascii_lowercase();
            CONDITION_WORDS.iter().any(|w| low.contains(w))
        })
        .map(|r| r.verdict.clone())
        .collect();
    let (branch, dir) = place(&rows[at].sha_cell);
    let base = rows[at].range().map(|(_, b)| b.to_string());
    Some(Candidate {
        repo: repo.to_string(),
        head,
        base,
        branch,
        dir,
        advisors,
        conditions,
    })
}
