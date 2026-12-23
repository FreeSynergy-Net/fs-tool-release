//! Test support: running the chain in a world, and the `gh run list` answer.

use std::path::Path;

use fs_release_chain::chain::Chain;
use fs_release_chain::ctx::{Ctx, Target, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::runner;
use fs_tool_sys::outcome::Outcome;

use super::World;

impl World {
    /// Runs the real chain file (all commands) with the given reach.
    pub fn run(&self, reach: Reach) -> Outcome {
        let chain = Chain::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../chains/release.chain.yaml"),
        )
        .unwrap();
        self.run_names(reach, &chain.names())
    }

    pub fn run_names(&self, reach: Reach, names: &[String]) -> Outcome {
        self.run_target(self.target(), reach, names)
    }

    /// Like `run_names`, with a changed target.
    pub fn run_target(&self, t: Target, reach: Reach, names: &[String]) -> Outcome {
        let runner = self.runner();
        let ledger = Ledger::new(&t.state_dir, &t.version);
        let ctx = Ctx::new(t, reach, Timing::standard(), &runner, &self.clock);
        runner::execute(&ctx, &ledger, names)
    }
}

/// `gh run list` answer: one run per (id, workflow, branch, status, conclusion).
pub fn run_json(sha: &str, rows: &[(u64, &str, &str, &str, &str)]) -> String {
    let items: Vec<String> = rows.iter().map(|(id, wf, br, st, co)| {
        format!("{{\"databaseId\":{id},\"workflowName\":\"{wf}\",\"status\":\"{st}\",\"conclusion\":\"{co}\",\"headSha\":\"{sha}\",\"headBranch\":\"{br}\",\"event\":\"push\"}}")
    }).collect();
    format!("[{}]", items.join(","))
}

/// Like [`run_json`], with the event of every run: (id, workflow, branch, event, status, conclusion).
pub fn run_json_events(sha: &str, rows: &[(u64, &str, &str, &str, &str, &str)]) -> String {
    let items: Vec<String> = rows.iter().map(|(id, wf, br, ev, st, co)| {
        format!("{{\"databaseId\":{id},\"workflowName\":\"{wf}\",\"status\":\"{st}\",\"conclusion\":\"{co}\",\"headSha\":\"{sha}\",\"headBranch\":\"{br}\",\"event\":\"{ev}\"}}")
    }).collect();
    format!("[{}]", items.join(","))
}
