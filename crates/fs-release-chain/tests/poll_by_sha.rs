//! Pattern: Arrange-Act-Assert (the wait for a run of one commit reads the runs OF THAT COMMIT: a tag run that is not among the newest 50 runs of the repo is still found).

use std::cell::RefCell;
use std::io;

use fs_release_chain::ctx::{Ctx, ReaderSetup, Target, Timing};
use fs_release_chain::meta::Reach;
use fs_release_chain::poll::{self, Filter, Verdict};
use fs_release_chain::reader::ReaderProfile;
use fs_tool_sys::sys::{Cmd, FakeClock, Out, Runner};

/// Answers every `gh api --include` with one scripted body and remembers the calls.
struct FakeGh {
    body: String,
    calls: RefCell<Vec<String>>,
}

/// The body of a query: the newest-50 list holds only other runs, the list of the head holds the release run.
fn body_of(args: &str, run: &str) -> String {
    if args.contains("head_sha=") {
        format!(r#"{{"workflow_runs":[{run}]}}"#)
    } else {
        r#"{"workflow_runs":[]}"#.to_string()
    }
}

impl Runner for FakeGh {
    fn run(&self, cmd: &Cmd) -> io::Result<Out> {
        self.calls.borrow_mut().push(cmd.args.join(" "));
        let text = format!(
            "HTTP/2.0 200 OK\nEtag: \"e1\"\nX-Ratelimit-Remaining: 4000\nX-Ratelimit-Reset: 9999999999\n\n{}",
            body_of(&cmd.args.join(" "), &self.body)
        );
        Ok(Out {
            code: 0,
            stdout: text,
            stderr: String::new(),
        })
    }
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn target(dir: &std::path::Path) -> Target {
    Target {
        repo_dir: dir.to_path_buf(),
        slug: "o/n".into(),
        branch: "b".into(),
        base: "main".into(),
        version: String::new(),
        release_dir: dir.to_path_buf(),
        catalog_dir: None,
        catalog_slug: "o/c".into(),
        verdict: None,
        run_id: None,
        runner_dir: dir.to_path_buf(),
        head: Some(SHA.into()),
        first_chain_ok: false,
        now_secs: 0,
        audit_log: dir.join("audit"),
        fake: false,
        state_dir: dir.join("state"),
        prerelease: true,
        wrapper: Vec::new(),
        krate: None,
    }
}

#[test]
fn a_run_of_the_head_outside_the_newest_fifty_is_found_by_the_wait() {
    let work = tempfile::tempdir().unwrap();
    let fake = FakeGh {
        body: format!(
            r#"{{"id":9,"name":"release","status":"completed","conclusion":"success","head_sha":"{SHA}","head_branch":"v0.2.0"}}"#
        ),
        calls: RefCell::new(Vec::new()),
    };
    let clock = FakeClock::default();
    let setup = ReaderSetup {
        profile: ReaderProfile::standard(),
        dir: work.path().join("reader"),
        session: "t".into(),
    };
    let ctx = Ctx::new(
        target(work.path()),
        Reach::Local,
        Timing::standard(),
        &fake,
        &clock,
    )
    .with_reader(setup);
    let filter = Filter {
        sha: SHA.into(),
        branch: Some("v0.2.0".into()),
        workflow: Some("release".into()),
        ..Filter::default()
    };
    match poll::wait(&ctx, "o/n", &filter).unwrap() {
        Verdict::Green(runs) => assert_eq!(runs.len(), 1),
        other => panic!("the release run of the head must be found: {other:?}"),
    }
}
