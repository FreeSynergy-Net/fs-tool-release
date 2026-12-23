//! Pattern: Guard (a precondition step in front of `tag`): the first tag of a repo is never set on a guess. When the remote
//! has no `v*` tag yet, the chain halts until the person says with `--first-chain-ok` that this is the first release chain.

use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// A repo with release tags passes; a repo without one needs `--first-chain-ok`.
pub struct FirstTag;

impl Step for FirstTag {
    fn meta(&self) -> Meta {
        Meta {
            name: "first-tag",
            risk: Risk::View,
            reach: Reach::Shared,
            preview: "The remote is asked whether {{repo}} has a release tag already; the first tag needs --first-chain-ok.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        check(f)
    }
}

/// The guard itself; `Tag` calls it too, so no way of running the tag (also `step tag` alone) goes around it.
pub(super) fn check(f: &Frame) -> StepResult {
    let t = &f.ctx.target;
    let text = git::out(
        f.ctx,
        &t.repo_dir,
        &["ls-remote", "--tags", "origin", "refs/tags/v*"],
    )?;
    let known = text.lines().filter(|l| l.contains("\trefs/tags/v")).count();
    if known > 0 {
        return Ok(Note::text(format!(
            "{known} release tag(s) on the remote, this is not the first ({})",
            short(f.head)
        )));
    }
    if t.first_chain_ok {
        return Ok(Note::text(format!(
            "first tag of {}: --first-chain-ok was given",
            t.slug
        )));
    }
    Err(Stop::halt(
        "first-tag",
        format!(
            "{} has no release tag yet: --first-chain-ok if the person knows this is the FIRST chain",
            t.slug
        ),
    ))
}
