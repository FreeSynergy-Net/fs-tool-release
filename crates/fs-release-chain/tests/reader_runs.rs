//! Pattern: Arrange-Act-Assert (the run lists of the chain through the reader: REST path with the full sha, counted, cached, mapped to runs).

use std::cell::RefCell;
use std::io;

use fs_release_chain::ctx::{Ctx, ReaderSetup, Target, Timing};
use fs_release_chain::gh;
use fs_release_chain::meta::Reach;
use fs_release_chain::reader::ReaderProfile;
use fs_release_chain::sys::{Cmd, FakeClock, Out, Runner};

/// Answers every `gh api --include` with one scripted body and remembers the calls.
struct FakeGh {
    body: String,
    calls: RefCell<Vec<String>>,
}

impl Runner for FakeGh {
    fn run(&self, cmd: &Cmd) -> io::Result<Out> {
        self.calls.borrow_mut().push(cmd.args.join(" "));
        let text = format!(
            "HTTP/2.0 200 OK\nEtag: \"e1\"\nX-Ratelimit-Remaining: 4000\nX-Ratelimit-Reset: 9999999999\n\n{}",
            self.body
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
fn a_run_list_of_a_head_is_read_by_full_sha_mapped_and_revalidated_each_time() {
    let work = tempfile::tempdir().unwrap();
    let fake = FakeGh {
        body: format!(
            r#"{{"workflow_runs":[{{"id":7,"name":"check","status":"completed","conclusion":"success","head_sha":"{SHA}","head_branch":"b"}},{{"id":8,"name":"windows","status":"in_progress","conclusion":null,"head_sha":"{SHA}","head_branch":null}}]}}"#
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
    let runs = gh::list_runs_of(&ctx, "o/n", SHA).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(
        (
            runs[0].id,
            runs[0].workflow.as_str(),
            runs[0].conclusion.as_str()
        ),
        (7, "check", "success")
    );
    assert_eq!(
        (
            runs[1].status.as_str(),
            runs[1].conclusion.as_str(),
            runs[1].head_branch.as_str()
        ),
        ("in_progress", "", "")
    );
    let again = gh::list_runs_of(&ctx, "o/n", SHA).unwrap();
    assert_eq!(again, runs);
    let calls = fake.calls.borrow();
    // the runs of an exact head can change (the fast-forward starts new runs on main): the second ask is confirmed by GitHub, never served blind from the cache
    assert_eq!(calls.len(), 2, "the second ask is revalidated: {calls:?}");
    assert!(calls[1].contains("If-None-Match"), "{calls:?}");
    assert!(
        calls[0].contains(&format!(
            "repos/o/n/actions/runs?head_sha={SHA}&per_page=100"
        )),
        "{calls:?}"
    );
    assert!(calls[0].starts_with("api --include"), "{calls:?}");
}

#[test]
fn without_a_reader_the_plain_gh_run_list_is_still_used() {
    let work = tempfile::tempdir().unwrap();
    let fake = FakeGh {
        body: "[]".into(),
        calls: RefCell::new(Vec::new()),
    };
    let clock = FakeClock::default();
    let ctx = Ctx::new(
        target(work.path()),
        Reach::Local,
        Timing::standard(),
        &fake,
        &clock,
    );
    drop(gh::list_runs_of(&ctx, "o/n", SHA));
    assert!(
        fake.calls.borrow()[0].starts_with("run list"),
        "{:?}",
        fake.calls.borrow()
    );
}
