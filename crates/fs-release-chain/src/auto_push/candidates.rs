//! Pattern: Specification – which head of a repo the verdict file puts up for landing: the NEWEST head with a standing `YES to land ff`, the advisors who said it on that exact sha, where
//! the head lives (branch and worktree from the sha cell), and the conditions the rows name in words. A condition in words is never decided by the machine: it is a stop for a person.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::approval::create_main::{advisor_of, advisors_saying};
use crate::approval::rows::{Row, Says};

/// Whole words in the NOTES cell that put a condition on a row or hold it back (the verdict cell is read by the whitelist `plain_landing`, never by a list of bad words).
const NOTE_WORDS: [&str; 14] = [
    "condition",
    "cond",
    "follows",
    "held",
    "once",
    "until",
    "unless",
    "waits",
    "after",
    "when",
    "if",
    "requires",
    "needs",
    "must",
];

/// Phrases of the notes cell that stop a row.
const NOTE_PHRASES: [&str; 4] = ["not yet", "only after", "lands only", "before a landing"];

fn stops_in_notes(note: &str) -> bool {
    let low = note.to_ascii_lowercase();
    NOTE_PHRASES.iter().any(|p| low.contains(p))
        || low
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| NOTE_WORDS.contains(&w))
}

/// The words a parenthesis of the plain form may hold: the class and the rows it asks for, nothing that can carry a condition.
const CLASS_WORDS: [&str; 14] = [
    "security", "normal", "machine", "design", "class", "a1", "a2", "a3", "a4", "row", "rows",
    "too", "second", "pair",
];

/// True for the plain agreed verdict cell and nothing else: `YES to land ff at exactly this head` (also `... on green branch CI` or `... on green CI`), then optionally `, no tag`, then
/// optionally ONE parenthesis that holds only class words. Any other phrasing ("after X", "same terms as my N", "in C7's lane", ...) is a condition a person decides.
#[must_use]
pub fn plain_landing(verdict: &str) -> bool {
    let low = verdict.trim().to_ascii_lowercase();
    let Some(rest) = low.strip_prefix("yes to land ff at exactly this head") else {
        return false;
    };
    let rest = rest.trim_start();
    let rest = rest
        .strip_prefix("on green branch ci")
        .or_else(|| rest.strip_prefix("on green ci"))
        .unwrap_or(rest)
        .trim_start();
    let rest = rest.strip_prefix(", no tag").unwrap_or(rest).trim();
    if rest.is_empty() {
        return true;
    }
    let Some(inner) = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')) else {
        return false;
    };
    !inner.contains(['(', ')'])
        && inner
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .all(|w| CLASS_WORDS.contains(&w))
}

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
    /// The verdict or note texts that are not the plain form, for the stop line.
    pub conditions: Vec<String>,
    /// The advisors whose newest row on this exact head refuses it (NO, NOT YET, withdrawn): one of them stops the head whatever the class needs.
    pub refused_by: BTreeSet<String>,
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
        .filter_map(|r| {
            if !plain_landing(&r.verdict) {
                return Some(r.verdict.clone());
            }
            let note = r.notes().unwrap_or_default();
            stops_in_notes(note).then(|| format!("note: {note}"))
        })
        .collect();
    let refused_by = refusers(rows, repo, &head);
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
        refused_by,
    })
}

/// The advisors whose NEWEST row on `head` refuses it; a later YES of the same advisor replaces the refusal. A refusal whose author cannot be named is kept as `?`.
fn refusers(rows: &[Row], repo: &str, head: &str) -> BTreeSet<String> {
    let mut last: std::collections::BTreeMap<String, bool> = std::collections::BTreeMap::new();
    for r in rows.iter().filter(|r| r.about(repo)) {
        let on_head = r.head() == Some(head);
        let refuses = r.withdraws(head) || (on_head && r.says(head) == Says::No);
        if !on_head && !refuses {
            continue;
        }
        let who = advisor_of(r).unwrap_or_else(|| "?".to_string());
        if refuses {
            last.insert(who, true);
        } else if grants_landing(r) && plain_landing(&r.verdict) && r.says(head) == Says::Yes {
            // only a later plain landing YES of the same advisor takes a refusal away (not a collect, a content YES or a tag row)
            last.insert(who, false);
        }
    }
    last.into_iter()
        .filter(|(_, refused)| *refused)
        .map(|(who, _)| who)
        .collect()
}
