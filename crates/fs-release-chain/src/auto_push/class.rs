//! Pattern: Adapter – the changes of `base..head` as the classifier of the review depth wants them, and the rows the class demands. The adapter never proves a format or a pin (no `Proof`), so a
//! change is never machine because of a recomputation here; and no head lands without ONE advisor row, whatever the class says (the land action does not call the classifier yet).

use fs_tool_allow_list::Listed;
use fs_tool_review_depth::{classify, Change, Data, Status};

/// The changes of `git diff --name-status -M` (tab separated: status letter, path, and the new path of a rename).
#[must_use]
pub fn changes_from_name_status(text: &str) -> Vec<Change> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut cells = line.split('\t');
        let (Some(status), Some(first)) = (cells.next(), cells.next()) else {
            continue;
        };
        let change = match status.chars().next() {
            Some('A') => Change {
                status: Status::Added,
                ..Change::modified(first)
            },
            Some('D') => Change {
                status: Status::Deleted,
                ..Change::modified(first)
            },
            Some('R') => Change {
                status: Status::Renamed,
                old_path: Some(first.to_string()),
                ..Change::modified(cells.next().unwrap_or(first))
            },
            _ => Change::modified(first),
        };
        out.push(change);
    }
    out
}

/// Marks the changes whose diff loosens a gate: the unified diff (`-U0`, all files) is read per file; a deleted `#[test]`, an added `#[ignore]` or an added `continue-on-error`.
pub fn mark_loosened(changes: &mut [Change], diff: &str) {
    let mut current: Option<String> = None;
    for line in diff.lines() {
        if let Some(path) = line.strip_prefix("+++ b/") {
            current = Some(path.to_string());
            continue;
        }
        let Some(path) = current.as_deref() else {
            continue;
        };
        let Some(change) = changes.iter_mut().find(|c| c.path == path) else {
            continue;
        };
        if line.starts_with('-') && !line.starts_with("---") && line.contains("#[test]") {
            change.removed_test = true;
        }
        if line.starts_with('+') && !line.starts_with("+++") {
            if line.contains("#[ignore") {
                change.added_ignore = true;
            }
            if line.contains("continue-on-error") {
                change.added_continue_on_error = true;
            }
        }
    }
}

/// How many advisor rows the head needs, and why: the class of the diff, at least one row.
#[must_use]
pub fn rows_needed(
    changes: &[Change],
    data: &Data,
    listed: &Listed,
    repo: &str,
    tool_repos: &[&str],
) -> (u32, String) {
    let v = classify(changes, data, listed, repo, tool_repos);
    let why = v
        .reasons
        .first()
        .cloned()
        .unwrap_or_else(|| "no reason named".to_string());
    (v.rows.max(1), format!("class {}: {why}", v.class.name()))
}
