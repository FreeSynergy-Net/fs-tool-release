//! Pattern: none (test). With a session verdict the flow pushes a release branch and nothing else: no tag, no catalog.
//! The remote is a local bare repo. The program is only run where it stops before it could write the audit log.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;
use std::process::Command;

use fs_release::flow::{self, BumpStep};
use fs_release::lift;
use fs_release::task::{run_all, Task};
use fs_release_chain::approval::SESSION_KIND;
use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::meta::Reach;
use fs_release_chain::outcome::Stop;
use fs_release_chain::sys::FakeClock;
use support::gh::MockGh;
use support::{git, World};

/// Which flow step: 1 tag, 2 push.
const TAG: usize = 1;
const PUSH: usize = 2;

fn session_file(w: &World, first: &str) {
    let text = format!(
        "{first}\nsession-verdict reviewer=C5(s-11) author=C4(s-12) model=m\nno findings\n"
    );
    fs::write(w.root().join("verdict.md"), text).unwrap();
}

/// Lifted and approved by a session verdict on `feat`; the list on origin/main gives the session kind `line`.
fn ready(public_ok: &str, line: &str) -> (World, String) {
    let w = World::new();
    w.flow_setup(public_ok);
    let list = w.rel().join(".fs/preapproved.toml");
    let text = fs::read_to_string(&list).unwrap();
    fs::write(&list, format!("{text}session-unproven = \"{line}\"\n")).unwrap();
    git(&w.rel(), &["commit", "--quiet", "-am", "session line"]);
    git(&w.rel(), &["push", "--quiet", "origin", "main"]);
    let mut o = w.online_opts();
    o.commit = true;
    let (r, code) = lift::run(&o, &w.runner());
    assert_eq!(code, 0, "{}", r.markdown());
    let head = git(&w.work(), &["rev-parse", "HEAD"]);
    session_file(&w, &format!("JA am {head}"));
    (w, head)
}

fn step(w: &World, which: usize, reach: Reach) -> Result<String, Stop> {
    let (runner, clock) = (w.runner(), FakeClock::default());
    let mut target = w.target();
    target.run_id = None;
    let mut c = Ctx::new(target, reach, Timing::standard(), &runner, &clock);
    c.verdict_kind = SESSION_KIND.to_string();
    let list = vec![flow::tasks().remove(which)];
    let (records, first) = run_all(&list, &c);
    match first {
        None => Ok(records[0].detail.clone()),
        Some((_, stop)) => Err(stop),
    }
}

fn halted(r: &Result<String, Stop>, want: &str) {
    assert!(
        matches!(r, Err(Stop::Halt { reason, .. }) if reason == want),
        "expected halt {want}, got {r:?}"
    );
}

#[test]
fn it_sets_the_local_tag_and_pushes_the_branch_only() {
    let (w, head) = ready("", "shared");
    step(&w, TAG, Reach::Shared).unwrap();
    assert!(!w.remote_has("refs/tags/v0.0.9"));
    let done = step(&w, PUSH, Reach::Shared).unwrap();
    let caveat = "; session-unproven proves nothing about who wrote the file";
    assert!(done.ends_with(caveat), "{done}");
    assert_eq!(git(&w.remote(), &["rev-parse", "refs/heads/feat"]), head);
    assert!(!w.remote_has("refs/tags/v0.0.9"), "the tag went out");
    let audit = w.audit();
    // Every line (tag and push, before and after the work) names the kind and the blob of the file.
    let file = w.root().join("verdict.md").display().to_string();
    let blob = git(&w.work(), &["hash-object", "--no-filters", &file]);
    let want = format!(" proof=session-unproven statement={blob}");
    assert_eq!(audit.lines().count(), 4, "{audit}");
    for line in audit.lines() {
        assert!(line.contains(" run=session-unproven "), "{line}");
        assert!(line.ends_with(&want), "{line}");
    }
    println!("{}", audit.lines().last().unwrap_or(""));
    assert!(!w.root().join("fake/approval-calls.log").exists());
}

#[test]
fn public_halts_for_push_and_bump_even_when_the_data_says_public() {
    let (w, _) = ready("opus-ja-1", "public");
    step(&w, TAG, Reach::Public).unwrap();
    halted(&step(&w, PUSH, Reach::Public), "verdict-reach");
    assert!(!w.remote_has("refs/heads/feat"));
    assert!(!w.remote_has("refs/tags/v0.0.9"));
    // `bump` with a published Pre-release (`gh` is a mock): the approval is next and does not reach it.
    let (mock, clock) = (MockGh::new(w.runner(), Some(false)), FakeClock::default());
    let mut target = w.target();
    target.run_id = None;
    let mut c = Ctx::new(target, Reach::Public, Timing::standard(), &mock, &clock);
    c.verdict_kind = SESSION_KIND.to_string();
    halted(&BumpStep.run(&c), "verdict-reach");
    assert_eq!(mock.dispatched(), Vec::<String>::new());
    assert!(!w.audit().contains("step=bump"), "{}", w.audit());
}

#[test]
fn without_a_session_line_in_the_data_nothing_leaves_the_machine() {
    let (w, _) = ready("", "local");
    step(&w, TAG, Reach::Shared).unwrap();
    halted(&step(&w, PUSH, Reach::Shared), "verdict-reach");
    assert!(!w.remote_has("refs/heads/feat"));
}

/// The program, in a worktree with a green lift report; returns its first output line.
fn program(w: &World, args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_fs-release"))
        .arg("tag")
        .arg(w.work())
        .args(["--version", "0.0.9"])
        .args(args)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    out.lines().next().unwrap_or("").to_string()
}

#[test]
fn the_program_takes_the_file_and_the_kind_and_the_runner_kind_still_has_no_run() {
    let w = World::new();
    w.flow_setup("");
    let head = git(&w.work(), &["rev-parse", "HEAD"]);
    git(&w.work(), &["checkout", "--quiet", "-B", "feat"]);
    let dir = w.work().join(".fs-release");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".gitignore"), "*\n").unwrap();
    let report = format!("{{\"ok\":true,\"head\":\"{head}\"}}");
    fs::write(dir.join("lift-report.json"), report).unwrap();
    // A NEIN: whatever goes wrong, no approval and so no line in the audit log of this machine.
    session_file(&w, &format!("NEIN am {head}"));
    let file = w.root().join("verdict.md").display().to_string();

    let session = ["--verdict", &file, "--verdict-kind", "session-unproven"];
    let line = program(&w, &session);
    assert!(line.starts_with("HALT tag review-no"), "{line}");
    assert!(line.ends_with(" verdict-kind=session-unproven"), "{line}");

    let line = program(&w, &["--verdict", &file]);
    assert!(line.starts_with("HALT tag review needs:"), "{line}");
    assert!(line.contains("--run-id"), "{line}");
    assert!(line.ends_with(" verdict-kind=runner"), "{line}");

    let line = program(&w, &["--verdict-kind", "session"]);
    assert!(line.starts_with("RED setup unknown verdict kind"), "{line}");
}
