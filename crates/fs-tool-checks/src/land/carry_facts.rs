//! Pattern: Facade (the few git questions the carry proof needs, answered as plain values for `carry_proof::judge`).
//!
//! The facts about the rows and the runs come from the caller (the land script reads the verdict file and the runs);
//! everything about the patch itself is read here from a git checkout, read only.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use super::carry_proof::{Facts, History, Landing, RowFacts};

fn is_ancestor(repo: &Path, ancestor: &str, descendant: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["merge-base", "--is-ancestor", ancestor, descendant])
        .status()
        .is_ok_and(|status| status.success())
}

/// What the caller already knows.
#[derive(Clone, Debug)]
pub struct Known {
    /// The rows of the earlier head.
    pub rows: RowFacts,
    /// Every run at the new sha ended green.
    pub new_runs_green: bool,
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|error| format!("git cannot be started: {error}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "git {}: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn patch_id(repo: &Path, base: &str, head: &str) -> Result<String, String> {
    let diff = git(repo, &["diff", base, head, "--", ".", ":!CHANGELOG.md"])?;
    let mut child = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["patch-id", "--stable"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("git patch-id cannot be started: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(diff.as_bytes())
            .map_err(|error| format!("git patch-id: {error}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|error| format!("git patch-id: {error}"))?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string())
}

fn files(repo: &Path, from: &str, to: &str) -> Result<BTreeSet<String>, String> {
    Ok(git(repo, &["diff", "--name-only", from, to])?
        .lines()
        .map(str::to_string)
        .collect())
}

/// The lines a patch adds to the changelog, or `None` when it removes or changes one.
fn changelog_added(repo: &Path, base: &str, head: &str) -> Result<Option<Vec<String>>, String> {
    let diff = git(repo, &["diff", "-U0", base, head, "--", "CHANGELOG.md"])?;
    let mut added = Vec::new();
    for line in diff.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if let Some(text) = line.strip_prefix('+') {
            added.push(text.to_string());
        } else if line.starts_with('-') {
            return Ok(None);
        }
    }
    Ok(Some(added))
}

fn changelog_lines(repo: &Path, revision: &str) -> Vec<String> {
    git(repo, &["show", &format!("{revision}:CHANGELOG.md")]).map_or_else(
        |_| Vec::new(),
        |text| text.lines().map(str::to_string).collect(),
    )
}

/// Reads the facts of a rebase: `old` is the earlier (rowed) head, `new` the head to land, `main` the target branch.
///
/// # Errors
/// A named line when git cannot answer; the caller then does not carry.
pub fn collect(
    repo: &Path,
    old: &str,
    new: &str,
    main: &str,
    known: &Known,
) -> Result<Facts, String> {
    let old_base = git(repo, &["merge-base", old, main])?.trim().to_string();
    let new_base = git(repo, &["merge-base", new, main])?.trim().to_string();
    Ok(Facts {
        old_patch_id: patch_id(repo, &old_base, old)?,
        new_patch_id: patch_id(repo, &new_base, new)?,
        touched_files: files(repo, &new_base, new)?,
        changed_on_main: files(repo, &old_base, &new_base)?,
        rows: known.rows.clone(),
        landing: Landing {
            runs_green: known.new_runs_green,
            fast_forward: is_ancestor(repo, main, new),
        },
        changelog_added_lines: changelog_added(repo, &new_base, new)?,
        old_changelog_added_lines: changelog_added(repo, &old_base, old)?,
        history: History {
            main_moved_forward: is_ancestor(repo, &old_base, &new_base),
            has_ci_patch: git(
                repo,
                &["cat-file", "-e", &format!("{new}:.fs/ci-patch.toml")],
            )
            .is_ok(),
        },
        new_changelog: changelog_lines(repo, new),
        main_changelog: changelog_lines(repo, main),
    })
}
