//! Pattern: Facade – one command in front of the three facts that make a fast-forward safe: the clone is at the commit
//! the caller named, the verdict names that commit (or one with the same tree), and `main` is its ancestor. Never forces.

use crate::approval::{self, verdict::is_full_sha};
use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// The clone head equals `--head` equals the commit of the verdict, and the base branch is an ancestor of it.
pub struct HeadFf;

impl Step for HeadFf {
    fn meta(&self) -> Meta {
        Meta {
            name: "head-ff",
            risk: Risk::View,
            reach: Reach::Shared,
            preview: "It is checked that {{sha}} is the named head, the reviewed commit, and a fast-forward of {{base}}.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        super::require_current_org(f)?;
        let t = &f.ctx.target;
        let Some(want) = t.head.as_deref().filter(|h| is_full_sha(h)) else {
            return Err(Stop::red("--head <full 40-character sha> is required"));
        };
        if want != f.head {
            return Err(Stop::red(format!(
                "head-mismatch: the clone is at {}, --head is {}",
                short(f.head),
                short(want)
            )));
        }
        approval::reviewed(f.ctx, f.head)?;
        git::fetch(f.ctx, &t.repo_dir, &t.base)?;
        let Some(base) = git::remote_branch(f.ctx, &t.repo_dir, &t.base)? else {
            return Err(Stop::red(format!(
                "{} does not exist on the remote",
                t.base
            )));
        };
        if !git::is_ancestor(f.ctx, &t.repo_dir, &base, f.head)? {
            return Err(Stop::red(format!(
                "{} is at {}, which is not an ancestor of {}: rebase needed (never forced)",
                t.base,
                short(&base),
                short(f.head)
            )));
        }
        Ok(Note::text(format!(
            "head {} is a fast-forward of {} at {}",
            short(f.head),
            t.base,
            short(&base)
        )))
    }
}
