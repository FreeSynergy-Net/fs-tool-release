//! Pattern: Guard (a precondition in front of the fast-forward): a head for a FROZEN module repo takes no pin, no rename and no value
//! switch (the Specification is `frozen_repos`; the list is data of this build). The changed files are read from git: the diff of the
//! base against the head; where git or a file cannot be read, the answer is no.

use crate::frozen_repos::{refusals_indexed, FileChange, FrozenRepos, Head};
use crate::git::{self, short};
use crate::index_repo::GhIndex;
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};
use fs_tool_sys::slug;

/// The text of `path` at `rev`: `Ok(None)` when the path is not there, an error when git cannot tell (no answer is a no).
fn at(f: &Frame, rev: &str, path: &str) -> Result<Option<String>, Stop> {
    let dir = &f.ctx.target.repo_dir;
    let unreadable = || {
        Stop::red(format!(
            "frozen-repo: {path} at {} cannot be read (fail closed)",
            short(rev)
        ))
    };
    let listed = git::raw(f.ctx, dir, &["ls-tree", "-z", rev, "--", path])?;
    if !listed.ok() {
        return Err(unreadable());
    }
    if listed.stdout.is_empty() {
        return Ok(None);
    }
    let shown = git::raw(f.ctx, dir, &["show", &format!("{rev}:{path}")])?;
    if shown.ok() {
        Ok(Some(shown.stdout))
    } else {
        Err(unreadable())
    }
}

/// The changed files of the head since it left the base branch of the remote (the merge base, never the moved tip: what main
/// gained meanwhile is not this head's change).
fn changes(f: &Frame, base: &str) -> Result<Vec<FileChange>, Stop> {
    let dir = &f.ctx.target.repo_dir;
    let fork = git::raw(f.ctx, dir, &["merge-base", base, f.head])?;
    let fork = fork.stdout.trim().to_string();
    if !fork.chars().all(|c| c.is_ascii_hexdigit()) || fork.is_empty() {
        return Err(Stop::red(format!(
            "frozen-repo: no merge base of {base} and {} (fail closed)",
            short(f.head)
        )));
    }
    let listed = git::raw(
        f.ctx,
        dir,
        &["diff", "--name-status", "-z", "--no-renames", &fork, f.head],
    )?;
    if !listed.ok() {
        return Err(Stop::red(format!(
            "frozen-repo: the diff {}..{} cannot be read (fail closed)",
            short(&fork),
            short(f.head)
        )));
    }
    // `-z`: status and path are separate NUL-terminated words, so a quoted or odd path stays whole. The status says which side must
    // exist: an added file has no old side, a deleted one no new side, a modified one both; a side that must exist and cannot be read
    // is a refusal, never "absent" (a failed read of a modified manifest must not look like a deleted one).
    let mut words = listed.stdout.split('\0').filter(|w| !w.is_empty());
    let mut out = Vec::new();
    while let (Some(status), Some(path)) = (words.next(), words.next()) {
        let need = |rev: &str| -> Result<String, Stop> {
            at(f, rev, path)?.ok_or_else(|| {
                Stop::red(format!(
                    "frozen-repo: {path} is listed as {status} but is not at {} (fail closed)",
                    short(rev)
                ))
            })
        };
        let (old, new) = match status {
            "A" => (None, Some(need(f.head)?)),
            "D" => (Some(need(&fork)?), None),
            "M" | "T" => (Some(need(&fork)?), Some(need(f.head)?)),
            other => {
                return Err(Stop::red(format!(
                    "frozen-repo: {path} has the change letter {other}, which this guard does not know (fail closed)"
                )))
            }
        };
        out.push(FileChange {
            path: path.to_string(),
            old,
            new,
        });
    }
    Ok(out)
}

/// What the head tree holds: the sheet files at the root and whether any `Cargo.toml` is left (a failed read is a refusal).
fn head(f: &Frame) -> Result<Head, Stop> {
    let dir = &f.ctx.target.repo_dir;
    let sheet =
        at(f, f.head, "commands.toml")?.is_some() && at(f, f.head, "metainfo.xml")?.is_some();
    let tree = git::raw(f.ctx, dir, &["ls-tree", "-r", "-z", "--name-only", f.head])?;
    if !tree.ok() {
        return Err(Stop::red(format!(
            "frozen-repo: the tree of {} cannot be read (fail closed)",
            short(f.head)
        )));
    }
    let manifest_left = tree
        .stdout
        .split('\0')
        .any(|p| p == "Cargo.toml" || p.ends_with("/Cargo.toml"));
    let lock_left = tree
        .stdout
        .split('\0')
        .any(|p| p == "Cargo.lock" || p.ends_with("/Cargo.lock"));
    Ok(Head {
        sheet,
        manifest_left,
        lock_left,
    })
}

/// Refuses the head of a frozen module repo that pins, renames or switches a value.
///
/// # Errors
/// [`Stop::Red`] naming the repo and every reason.
pub fn require(f: &Frame) -> Result<(), Stop> {
    let repos = FrozenRepos::shipped().map_err(|e| Stop::red(format!("frozen-repo: {e}")))?;
    let name = slug::name(&f.ctx.target.slug);
    let Some(entry) = repos.find(name) else {
        return Ok(());
    };
    let base = format!("origin/{}", f.ctx.target.base);
    let why = refusals_indexed(
        entry,
        &changes(f, &base)?,
        head(f)?,
        Some(&GhIndex::new(f.ctx)),
    );
    if why.is_empty() {
        return Ok(());
    }
    let words: Vec<String> = why.iter().map(ToString::to_string).collect();
    Err(Stop::red(format!(
        "frozen-repo: {name} is frozen ({}, since {}): {} in {}; only bug fixes, security fixes, kit rows, docs and the conversion land",
        entry.class,
        entry.since,
        words.join(", "),
        short(f.head)
    )))
}

/// The same guard as a command of its own (`fs-release-chain step frozen-repo`): the landings that do not pass `merge-ff` call it.
pub struct FrozenRepo;

impl Step for FrozenRepo {
    fn meta(&self) -> Meta {
        Meta {
            name: "frozen-repo",
            risk: Risk::View,
            reach: Reach::Local,
            preview: "The change of {{sha}} against {{base}} is looked at: a frozen module repo takes no pin, rename or value switch.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        require(f)?;
        Ok(Note::text(format!(
            "{} is not frozen, or the change of {} is no pin, rename or value switch",
            slug::name(&f.ctx.target.slug),
            short(f.head)
        )))
    }
}
