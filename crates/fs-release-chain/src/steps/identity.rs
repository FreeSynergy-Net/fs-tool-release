//! Pattern: Adapter – the existing bash gate `scripts/identity-check` behind the `Step` interface (no second copy of the rule).
//! Exit code of the script: 0 green, 1 a commit has another author or committer (RED), 2 the check itself failed (HALT).

use std::path::Path;

use crate::git::short;
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};
use fs_tool_sys::sys::Cmd;

/// Author and committer of every commit of `origin/<base>..head` is `FreeSynergy <support@freesynergy.net>`.
pub struct Identity;

/// What the script says in one line: the first non-empty line of stderr, else of stdout.
fn reason(o: &fs_tool_sys::sys::Out) -> String {
    o.first_error()
}

/// Runs the gate script of the release checkout on the clone, against `origin/<base>`.
fn script_cmd(release_dir: &Path, repo_dir: &Path, base: &str) -> Cmd {
    Cmd {
        program: release_dir
            .join("scripts/identity-check")
            .display()
            .to_string(),
        args: vec![repo_dir.display().to_string(), format!("origin/{base}")],
        cwd: Some(repo_dir.to_path_buf()),
        ..Cmd::default()
    }
}

impl Step for Identity {
    fn meta(&self) -> Meta {
        Meta {
            name: "identity",
            risk: Risk::View,
            reach: Reach::Shared,
            preview: "It is checked that every commit of {{base}}..{{sha}} has FreeSynergy <support@freesynergy.net> as author and committer.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        super::require_current_org(f)?;
        let t = &f.ctx.target;
        let cmd = script_cmd(&t.release_dir, &t.repo_dir, &t.base);
        let o = f.ctx.runner.run(&cmd).map_err(|e| {
            Stop::halt(
                "identity-error",
                format!("scripts/identity-check cannot be started: {e}"),
            )
        })?;
        match o.code {
            0 => Ok(Note::text(format!(
                "identity ok at {}: {}",
                short(f.head),
                o.stdout
                    .lines()
                    .last()
                    .unwrap_or("author and committer are FreeSynergy")
            ))),
            1 => Err(Stop::red(format!("identity: {}", reason(&o)))),
            code => Err(Stop::halt(
                "identity-error",
                format!("scripts/identity-check rc {code}: {}", reason(&o)),
            )),
        }
    }
}
