//! Pattern: Strategy – the verifier "only the proof of the runner counts": the verdict is handed to `fs-release
//! check-approval`, which accepts it only with a cost-log row, a run record and a byte-equal report of the runner.

use crate::approval::verdict::{relation, Relation, Verdict};
use crate::approval::{ApprovalVerifier, Proof};
use crate::ctx::Ctx;
use crate::git::short;
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::sys::Cmd;

/// The folder of the runner (`api-kosten.log`, `out-*.json`) whose proof the approval needs. Fixed like the audit log: there is
/// no command line option that points a run at another folder (a self-made log would make "only the runner counts" a formality).
pub const RUNNER_DIR: &str = "/srv/FreeSynergy/.scratch/api-runner";

/// A JA counts for exactly the head (or a commit with the same tree) and only with the runner's proof for that commit.
pub struct RunnerProof;

impl ApprovalVerifier for RunnerProof {
    fn check(&self, ctx: &Ctx, head: &str) -> Result<Proof, Stop> {
        let t = &ctx.target;
        let (Some(file), Some(run_id)) = (&t.verdict, &t.run_id) else {
            return Err(Stop::halt(
                "review",
                "--verdict <file> and --run-id <id> of the review run",
            ));
        };
        let (v, _) = Verdict::load(file)?;
        let Some(named) = v.sha else {
            return Err(Stop::red(format!(
                "{}: first line is not `JA am <40 hex>`",
                file.display()
            )));
        };
        if !v.yes {
            return Err(Stop::halt(
                "review-no",
                format!("a new review of {} (verdict was not JA)", short(head)),
            ));
        }
        let tree_equal = match relation(ctx, &named, head) {
            Relation::Same => false,
            Relation::TreeEqual => true,
            Relation::Other => {
                return Err(Stop::red(format!(
                    "approval-stale: JA is for {}, the head is {} with another tree",
                    short(&named),
                    short(head)
                )));
            }
        };
        let cmd = Cmd {
            program: "fs-release".into(),
            args: vec![
                "check-approval".into(),
                file.display().to_string(),
                "--sha".into(),
                named.clone(),
                "--run-id".into(),
                run_id.clone(),
                "--runner-dir".into(),
                t.runner_dir.display().to_string(),
            ],
            ..Cmd::default()
        };
        let o = ctx.runner.run(&cmd)?;
        if !o.ok() {
            return Err(Stop::red(format!(
                "no runner proof for {}: {}",
                short(&named),
                o.first_error()
            )));
        }
        Ok(Proof {
            approved: named,
            run_id: run_id.clone(),
            tree_equal,
            acknowledged: None,
        })
    }
}
