//! Pattern: Facade (the command line of `check-approval` in, the proof of `verify` behind it; rc 0 a runner proof exists, rc 1 refused).

use std::path::PathBuf;

use clap::Args;

use super::{run_records, verify, Evidence};

/// `JA am <SHA>` only with the proof of the runner (cost-log row, run record, byte-equal report).
#[derive(Args, Clone)]
pub struct ApprovalArgs {
    /// The verdict file (`review-<topic>-opus.md`).
    verdict: PathBuf,
    /// The full 40-character SHA that is to be pushed.
    #[arg(long)]
    sha: String,
    /// The run id of the review run (`runid=` of run.sh, last column of the cost log).
    #[arg(long)]
    run_id: String,
    /// The folder of the runner (`api-kosten.log`, `out-*.json`).
    #[arg(long, default_value = "/srv/FreeSynergy/.scratch/api-runner")]
    runner_dir: PathBuf,
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &ApprovalArgs) -> i32 {
    let (verdict, log) = (
        std::fs::read_to_string(&a.verdict),
        std::fs::read_to_string(a.runner_dir.join("api-kosten.log")),
    );
    let (Ok(verdict), Ok(log)) = (verdict, log) else {
        println!("RED check-approval: verdict file or cost log not readable");
        return 1;
    };
    let records = run_records(&a.runner_dir, &log, &a.run_id);
    let ev = Evidence {
        verdict: &verdict,
        sha: &a.sha,
        run_id: &a.run_id,
        log: &log,
        records: &records,
    };
    match verify(&ev) {
        Ok(()) => {
            println!(
                "GREEN check-approval: JA am {} has a runner proof ({})",
                a.sha, a.run_id
            );
            0
        }
        Err(e) => {
            println!("RED check-approval: {e}");
            1
        }
    }
}
