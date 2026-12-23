//! Pattern: Specification – the remote itself is asked, and only its answer counts: after push and tag, `git ls-remote` has to
//! show the checked commit on the base branch AND as the target of the annotated tag (`^{}`). The answer is the evidence line.

use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// `refs/heads/<base>` and `refs/tags/<tag>^{}` on the remote both name the checked commit.
pub struct LsRemoteProof;

/// The sha `ls-remote` printed for exactly `name`, when there is such a line.
fn sha_of<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|l| {
        l.split_once('\t')
            .filter(|(_, r)| *r == name)
            .map(|(s, _)| s.trim())
    })
}

/// One reference: its line must exist and name `head`.
fn confirm(text: &str, name: &str, head: &str) -> Result<String, Stop> {
    match sha_of(text, name) {
        None => Err(Stop::red(format!(
            "ls-remote-proof: {name} is not on the remote"
        ))),
        Some(s) if s == head => Ok(format!("{name} {s}")),
        Some(s) => Err(Stop::red(format!(
            "ls-remote-proof: {name} is at {}, not at {}",
            short(s),
            short(head)
        ))),
    }
}

impl Step for LsRemoteProof {
    fn meta(&self) -> Meta {
        Meta {
            name: "ls-remote-proof",
            risk: Risk::View,
            reach: Reach::Shared,
            preview: "The remote is asked: {{base}} and the tag {{tag}} must both show {{sha}}.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        super::require_current_org(f)?;
        let t = &f.ctx.target;
        let (branch, tag) = (
            format!("refs/heads/{}", t.base),
            format!("refs/tags/{}^{{}}", t.tag()),
        );
        let text = git::out(f.ctx, &t.repo_dir, &["ls-remote", "origin", &branch, &tag])?;
        let b = confirm(&text, &branch, f.head)?;
        let g = confirm(&text, &tag, f.head)?;
        Ok(Note::text(format!("ls-remote proof: {b}; {g}"))
            .with("proof-branch", b)
            .with("proof-tag", g))
    }
}
