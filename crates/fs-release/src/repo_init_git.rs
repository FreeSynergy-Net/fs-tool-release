//! Pattern: Facade (the git part of `repo-init --git`: the landable shape of a new repo, `main` at a first commit and the CI files on a first reviewed branch).
//!
//! A landing needs a base to fast-forward; a repo whose first commit already carries the callers has none, and nobody must create `main` by hand.
//! With `--git` the new repo gets `main` at ONE commit (README + CHECKLIST, so the repo has its description and its own checklist from the first minute)
//! and a branch off it that holds everything else: that branch is pushed, reviewed and landed like any other. Nothing is pushed here, and the GitHub
//! repo itself stays the strategy's step (`gh repo create`).

use std::path::Path;
use std::process::Command;

/// The branch that carries the callers and everything else of the first review.
pub const FIRST_BRANCH: &str = "unreviewed/first-landing";

/// The two files of the first commit on `main`: `(path, content)`.
#[must_use]
pub fn first_commit_files(name: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "README.md",
            format!("# {name}\n\nA repository of FreeSynergy. What it is for is written in `CHECKLIST.md` until the first release.\n"),
        ),
        (
            "CHECKLIST.md",
            format!("# {name} checklist\n\nWhat is left to complete this repo (English; public, no internal notes).\n\n- [ ] first landing: the branch `{FIRST_BRANCH}` is reviewed and landed\n"),
        ),
    ]
}

/// The identity of the first commits when the machine has none configured (the same author line the module workspace names).
const FALLBACK_IDENTITY: [&str; 4] = [
    "-c",
    "user.name=FreeSynergy",
    "-c",
    "user.email=support@freesynergy.net",
];

fn has_identity(dir: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["config", "user.email"])
        .output()
        .is_ok_and(|o| o.status.success() && !o.stdout.is_empty())
}

fn git(dir: &Path, args: &[&str]) -> Result<(), String> {
    let mut cmd = Command::new("git");
    if args.first() == Some(&"commit") && !has_identity(dir) {
        cmd.args(FALLBACK_IDENTITY);
    }
    let out = cmd
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Makes `dir` a repo with `main` at the first commit and switches to the first branch; the caller then writes the files and calls [`commit_branch`].
///
/// # Errors
/// A text when `dir` is already a git repo (or holds README/CHECKLIST), or a git call fails (no identity configured, ...): nothing is half done on purpose, the checkout is new.
pub fn begin(dir: &Path, name: &str) -> Result<(), String> {
    if dir.join(".git").symlink_metadata().is_ok() {
        return Err(format!(
            "{} is a git repo already: `--git` only starts a NEW repo",
            dir.display()
        ));
    }
    let first = first_commit_files(name);
    for (path, _) in &first {
        if dir.join(path).symlink_metadata().is_ok() {
            return Err(format!("{path} exists already: nothing was written"));
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    git(dir, &["init", "-q", "-b", "main"])?;
    for (path, content) in &first {
        std::fs::write(dir.join(path), content).map_err(|e| format!("{path}: {e}"))?;
    }
    git(dir, &["add", "--", "README.md", "CHECKLIST.md"])?;
    git(
        dir,
        &[
            "commit",
            "-q",
            "-m",
            "first commit: README and checklist\n\nWritten by `fs-release repo-init --git`.",
        ],
    )?;
    git(dir, &["switch", "-q", "-c", FIRST_BRANCH])
}

/// Commits everything `repo-init` wrote on the first branch.
///
/// # Errors
/// A text when a git call fails.
pub fn commit_branch(dir: &Path, name: &str) -> Result<(), String> {
    git(dir, &["add", "-A"])?;
    git(
        dir,
        &[
            "commit",
            "-q",
            "-m",
            &format!("{name}: CI callers pinned to a reviewed tool state, release profile\n\nWritten by `fs-release repo-init --git`."),
        ],
    )
}
