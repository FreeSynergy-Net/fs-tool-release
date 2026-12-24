//! Pattern: Arrange-Act-Assert (the step `all-green-main` against a fake runner: the per-commit run list holds only the branch runs, the push runs of main are
//! found by the second look at the branch list; a pending main run is never green, no main run keeps the branch runs as proof, the CI load rule R1).

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

use fs_release_chain::ctx::{Ctx, Target, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::steps::{AllGreenMain, Frame, Step};
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::sys::{Cmd, FakeClock, Out, Runner};

const HEAD: &str = "1111111111111111111111111111111111111111";
const OLD: &str = "2222222222222222222222222222222222222222";
const TREE: &str = "aaaa";

struct Fake {
    /// (id, workflow, status, conclusion, branch) seen by the per-commit list (`--commit`)
    by_commit: Vec<(u64, &'static str, &'static str, &'static str, &'static str)>,
    /// the same shape, seen by the branch list (`--branch main`)
    by_branch: Vec<(u64, &'static str, &'static str, &'static str, &'static str)>,
    trees: BTreeMap<&'static str, &'static str>,
}

fn rows(list: &[(u64, &'static str, &'static str, &'static str, &'static str)]) -> String {
    let rows: Vec<String> = list.iter().map(|(id, w, s, k, b)| format!(
        r#"{{"databaseId":{id},"workflowName":"{w}","status":"{s}","conclusion":"{k}","headSha":"{HEAD}","headBranch":"{b}","event":"push"}}"#)).collect();
    format!("[{}]", rows.join(","))
}

impl Runner for Fake {
    fn run(&self, c: &Cmd) -> io::Result<Out> {
        let ok = |s: String| Out {
            code: 0,
            stdout: s,
            stderr: String::new(),
        };
        let no = Out {
            code: 1,
            stdout: String::new(),
            stderr: "error: none".into(),
        };
        let a: Vec<&str> = c.args.iter().map(String::as_str).collect();
        Ok(match (c.program.as_str(), a.as_slice()) {
            ("gh", ["run", "list", rest @ ..]) if rest.contains(&"--branch") => {
                ok(rows(&self.by_branch))
            }
            ("gh", ["run", "list", ..]) => ok(rows(&self.by_commit)),
            ("gh", ["api", path, ..]) if path.contains("/jobs") => ok("0".to_string()),
            ("git", ["show", spec]) if spec.ends_with(":.fs/release.toml") => no,
            ("git", ["rev-parse", "--verify", "--quiet", spec]) => {
                let sha = spec.trim_end_matches("^{tree}");
                self.trees.get(sha).map_or(no, |t| ok((*t).to_string()))
            }
            _ => no,
        })
    }
}

fn target(slug: &str, dir: &std::path::Path) -> Target {
    Target {
        repo_dir: PathBuf::from("/nonexistent"),
        slug: slug.into(),
        branch: "b".into(),
        base: "main".into(),
        version: "0.0.1".into(),
        release_dir: PathBuf::new(),
        catalog_dir: None,
        catalog_slug: String::new(),
        verdict: None,
        run_id: None,
        runner_dir: PathBuf::new(),
        head: None,
        first_chain_ok: false,
        now_secs: 0,
        audit_log: PathBuf::new(),
        fake: false,
        state_dir: dir.to_path_buf(),
        prerelease: true,
        wrapper: Vec::new(),
        krate: None,
    }
}

fn go(f: &Fake) -> Result<String, Stop> {
    let dir = tempfile::tempdir().unwrap();
    let clock = FakeClock::default();
    let ctx = Ctx::new(
        target("FreeSynergy-Net/fs-x", dir.path()),
        Reach::Shared,
        Timing::standard(),
        f,
        &clock,
    );
    let ledger = Ledger::new(dir.path(), "0.0.1");
    let frame = Frame {
        ctx: &ctx,
        ledger: &ledger,
        head: HEAD,
    };
    AllGreenMain.run(&frame).map(|n| n.data["evidence"].clone())
}

fn fake(by_branch: Vec<(u64, &'static str, &'static str, &'static str, &'static str)>) -> Fake {
    Fake {
        by_commit: vec![
            (1, "check", "completed", "success", "unreviewed/b"),
            (2, "windows", "completed", "success", "unreviewed/b"),
        ],
        by_branch,
        trees: BTreeMap::from([(HEAD, TREE), (OLD, TREE)]),
    }
}

#[test]
fn no_run_on_main_keeps_the_branch_runs_as_proof() {
    let block = go(&fake(vec![])).unwrap();
    assert!(block.contains("run #1 check success") && block.contains("unreviewed/b"));
}

#[test]
fn a_pending_main_run_missing_from_the_commit_list_halts_ci_pending() {
    let f = fake(vec![(9, "check", "in_progress", "", "main")]);
    let stop = go(&f).unwrap_err();
    assert!(
        matches!(&stop, Stop::Halt { reason, .. } if reason == "ci-pending"),
        "{stop:?}"
    );
}

#[test]
fn a_finished_main_run_from_the_branch_list_is_green_and_named() {
    let f = fake(vec![(9, "check", "completed", "success", "main")]);
    let block = go(&f).unwrap();
    assert!(
        block.contains("run #9 check success") && block.contains("on main"),
        "{block}"
    );
}

#[test]
fn a_red_main_run_from_the_branch_list_is_red() {
    let f = fake(vec![(9, "check", "completed", "failure", "main")]);
    assert!(matches!(go(&f).unwrap_err(), Stop::Red { .. }));
}
