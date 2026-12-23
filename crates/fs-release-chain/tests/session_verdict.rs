//! Test of the kind `session-unproven`: what its file must say, what it records, how far it reaches, and that it neither
//! passes on a runner proof nor borrows one.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_release_chain::approval::{verify, SESSION_KIND};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::{runner, Ctx, Timing};
use fs_tool_sys::outcome::Outcome;
use fs_tool_sys::outcome::Stop;
use support::flow::{all_green, stopped_at};
use support::{git, World};

const CLAIMS: &str = "session-verdict reviewer=C5(s-11) author=C4(s-12) model=opus-5.1";

fn write(w: &World, text: &str) {
    fs::write(w.root().join("verdict.md"), text).unwrap();
}

fn good(sha: &str) -> String {
    format!("JA am {sha}\n{CLAIMS}\nfindings: none\n")
}

fn run(w: &World, reach: Reach, step: &str, run_id: Option<&str>) -> Outcome {
    let r = w.runner();
    let mut target = w.target();
    target.run_id = run_id.map(str::to_string);
    let mut ctx = Ctx::new(target, reach, Timing::standard(), &r, &w.clock);
    ctx.verdict_kind = SESSION_KIND.to_string();
    let ledger = Ledger::new(&ctx.target.state_dir, &ctx.target.version);
    runner::execute(&ctx, &ledger, &[step.to_string()])
}

fn approval(w: &World) -> Outcome {
    run(w, Reach::Local, "approval", None)
}

fn assert_stop(w: &World, text: &str, at: &str, line: &str) {
    write(w, text);
    let o = approval(w);
    assert_eq!(stopped_at(&o), at, "{text:?}: {}", o.line());
    assert!(o.line().contains(line), "{text:?}: {}", o.line());
}

fn checker_asked(w: &World) -> bool {
    w.fake().join("approval-calls.log").exists()
}

fn nothing_published(w: &World) -> bool {
    git(&w.origin(), &["branch", "--list", "unreviewed/feat"]).is_empty()
        && !w.root().join("audit/AUDIT.log").exists()
}

#[test]
fn the_first_line_is_a_plain_ja_for_this_head() {
    let w = World::new();
    let sha = w.head();
    let old = git(&w.work(), &["rev-parse", "HEAD~1"]);
    let t = |first: &str| format!("{first}\n{CLAIMS}\n");
    for first in [
        "JA".to_string(),
        format!("JA am {}", &sha[..12]),
        format!("JA am {sha} if CI is green"),
        format!("YES am {sha} x"),
        String::new(),
    ] {
        let o = {
            write(&w, &t(&first));
            approval(&w)
        };
        assert!(!matches!(o, Outcome::Done { .. }), "{first}: {}", o.line());
    }
    let no = t(&format!("NEIN am {sha}"));
    assert_stop(&w, &no, "halt approval review-no", "not JA");
    let stale = t(&format!("JA am {old}"));
    assert_stop(&w, &stale, "red approval", "approval-stale");
    fs::remove_file(w.root().join("verdict.md")).unwrap();
    assert_eq!(stopped_at(&approval(&w)), "halt approval review");
}

#[test]
fn a_commit_with_the_same_tree_counts_and_is_named() {
    let w = World::new();
    let sha = w.head();
    write(&w, &good(&sha));
    git(
        &w.work(),
        &["commit", "--quiet", "--amend", "-m", "reworded"],
    );
    let o = approval(&w);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains("tree-equal"), "{}", o.line());
}

#[test]
fn the_second_line_is_required_in_its_form() {
    let w = World::new();
    let sha = w.head();
    for second in [
        "",
        "no findings",
        "session-verdict reviewer=C5(a) author=C4(b)",
        "session-verdict reviewer=C5 author=C4(b) model=m",
        "session-verdict reviewer=C5(a) author=(b) model=m",
        "session-verdict reviewer=C5(a) author=C4(b) model=",
        "session-verdict author=C4(b) reviewer=C5(a) model=m",
        "session-verdict reviewer=C5(a) author=C4(b) model=m extra",
        "reviewer=C5(a) author=C4(b) model=m",
    ] {
        let text = format!("JA am {sha}\n{second}\n{CLAIMS}\n");
        assert_stop(&w, &text, "red approval", "second line is not");
    }
}

#[test]
fn the_same_session_as_reviewer_and_author_is_refused() {
    let w = World::new();
    let sha = w.head();
    for (reviewer, author) in [
        ("C4(s-12)", "C4(s-12)"),
        ("C5(s-12)", "C4(s-12)"),
        ("C4(S-12)", "C4(s-12)"),
    ] {
        let text =
            format!("JA am {sha}\nsession-verdict reviewer={reviewer} author={author} model=m\n");
        assert_stop(&w, &text, "red approval", "the same session");
    }
}

#[test]
fn the_blob_id_of_the_file_is_the_statement_and_follows_the_content() {
    let w = World::new();
    let sha = w.head();
    let blob = |w: &World| {
        let path = w.root().join("verdict.md").display().to_string();
        git(&w.work(), &["hash-object", "--no-filters", &path])
    };
    let r = w.runner();
    let mut target = w.target();
    target.run_id = None;
    let mut ctx = Ctx::new(target, Reach::Local, Timing::standard(), &r, &w.clock);
    ctx.verdict_kind = SESSION_KIND.to_string();
    write(&w, &good(&sha));
    let first = verify(&ctx, &sha).unwrap();
    assert_eq!(first.statement.as_deref(), Some(blob(&w).as_str()));
    assert_eq!(first.kind, SESSION_KIND);
    assert_eq!(first.floor, Reach::Shared);
    assert_eq!(first.proof.run_id, SESSION_KIND);
    write(&w, &format!("{}one more line\n", good(&sha)));
    let second = verify(&ctx, &sha).unwrap();
    assert_eq!(second.statement.as_deref(), Some(blob(&w).as_str()));
    assert_ne!(first.statement, second.statement);
    let o = approval(&w);
    let want = format!("by session-unproven statement {}", blob(&w));
    assert!(o.line().contains(&want), "{}", o.line());
}

#[test]
fn the_run_log_and_the_report_say_the_kind_and_the_statement() {
    let w = World::new();
    write(&w, &good(&w.head()));
    assert!(matches!(approval(&w), Outcome::Done { .. }));
    let path = w.root().join("verdict.md").display().to_string();
    let blob = git(&w.work(), &["hash-object", "--no-filters", &path]);
    let t = w.target();
    let entry = Ledger::new(&t.state_dir, &t.version)
        .last_ok("approval", &w.head())
        .unwrap();
    assert_eq!(
        entry.data.get("proof").map(String::as_str),
        Some(SESSION_KIND)
    );
    assert_eq!(entry.data.get("statement"), Some(&blob));
    // The report of a later run of the other kind still says what THIS approval was.
    let r = w.runner();
    let ctx = Ctx::new(w.target(), Reach::Local, Timing::standard(), &r, &w.clock);
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let o = runner::execute(&ctx, &ledger, &["report".to_string()]);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    let report = t.state_dir.join(format!("report-{}.txt", t.version));
    let report = fs::read_to_string(report).unwrap();
    let want = format!(" proof=session-unproven statement={blob}");
    assert!(
        report
            .lines()
            .any(|l| l.starts_with("approval: ") && l.ends_with(&want)),
        "{report}"
    );
}

#[test]
fn the_named_session_kind_does_not_pass_on_a_runner_proof() {
    let w = World::new();
    w.approve(&w.head(), "JA");
    let o = approval(&w);
    assert_eq!(stopped_at(&o), "red approval", "{}", o.line());
    assert!(o.line().contains("second line is not"), "{}", o.line());
    assert!(!checker_asked(&w));
}

#[test]
fn it_never_asks_the_runner_and_takes_no_run_id() {
    let w = World::new();
    write(&w, &good(&w.head()));
    let o = run(&w, Reach::Local, "approval", Some("run1"));
    assert_eq!(stopped_at(&o), "red approval", "{}", o.line());
    assert!(o.line().contains("--run-id"), "{}", o.line());
    assert!(matches!(approval(&w), Outcome::Done { .. }));
    assert!(!checker_asked(&w));
}

#[test]
fn a_data_line_saying_public_still_halts_a_public_step() {
    let w = World::new();
    let sha = w.head();
    write(&w, &good(&sha));
    all_green(&w, &sha);
    let rel = w.root().join("rel");
    let list = rel.join(".fs/preapproved.toml");
    let text = fs::read_to_string(&list).unwrap();
    let head = text.split("[verdict-reach]").next().unwrap();
    let table = "[verdict-reach]\nrunner = \"public\"\nsession-unproven = \"public\"\n";
    fs::write(&list, format!("{head}{table}")).unwrap();
    git(&rel, &["commit", "--quiet", "-am", "wide"]);
    git(&rel, &["push", "--quiet", "origin", "main"]);
    let o = run(&w, Reach::Public, "push", None);
    assert_eq!(stopped_at(&o), "halt push verdict-reach", "{}", o.line());
    assert!(
        o.line().contains("accepted for shared only"),
        "{}",
        o.line()
    );
    assert!(nothing_published(&w));
}

#[test]
fn a_missing_review_file_is_a_halt_not_a_pass() {
    let w = World::new();
    let r = w.runner();
    let mut target = w.target();
    target.run_id = None;
    target.verdict = None;
    let mut ctx = Ctx::new(target, Reach::Local, Timing::standard(), &r, &w.clock);
    ctx.verdict_kind = SESSION_KIND.to_string();
    let stop = verify(&ctx, &w.head()).unwrap_err();
    assert!(matches!(stop, Stop::Halt { reason, .. } if reason == "review"));
}
