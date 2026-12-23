//! Test of the landing chains with the kind `advisor-rows-unproven`: main moves only with full coverage, the tag only with
//! a grant, and `[verdict-reach]` decides whether rows count at all.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/landing.rs"]
mod landing;
#[path = "support/rows.rs"]
mod rows;
mod support;

use std::fs;

use fs_release_chain::approval::{Ack, ROWS_KIND};
use fs_release_chain::chain::Chain;
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::{runner, Ctx, Timing};
use fs_tool_sys::outcome::Outcome;
use landing::{chain_file, ready, target};
use rows::{main_sha, row, write};
use support::flow::stopped_at;
use support::{git, World};

fn allow_rows(w: &World) {
    let rel = w.root().join("rel");
    let list = rel.join(".fs/preapproved.toml");
    let text = fs::read_to_string(&list).unwrap() + &format!("{ROWS_KIND} = \"public\"\n");
    fs::write(&list, text).unwrap();
    git(&rel, &["commit", "--quiet", "-am", "rows"]);
    git(&rel, &["push", "--quiet", "origin", "main"]);
}

fn run(w: &World, sha: &str, file: &str, acks: &[&str]) -> Outcome {
    let calls = Chain::load(&chain_file(file)).unwrap().calls();
    let mut t = target(w, sha, true);
    t.run_id = None;
    let r = w.runner();
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let mut ctx = Ctx::new(t, Reach::Public, Timing::standard(), &r, &w.clock);
    ctx.verdict_kind = ROWS_KIND.to_string();
    ctx.acks = acks.iter().map(|a| Ack::parse(a).unwrap()).collect();
    runner::execute_calls(&ctx, &ledger, &calls)
}

fn grant(w: &World, sha: &str, verdict: &str) {
    write(w, &[row("fs-demo", sha, &main_sha(w), 2, verdict)]);
}

#[test]
fn ff_lands_with_a_row_for_every_commit_and_not_without() {
    let (w, sha) = ready();
    allow_rows(&w);
    let before = git(&w.origin(), &["rev-parse", "main"]);
    let first = git(&w.work(), &["rev-parse", "HEAD~1"]);
    write(&w, &[row("fs-demo", &sha, &first, 1, "YES to land ff")]);
    let o = run(&w, &sha, "ff", &[]);
    assert_eq!(stopped_at(&o), "red approval", "{}", o.line());
    assert_eq!(git(&w.origin(), &["rev-parse", "main"]), before);
    let ack = format!("{}=version only", &first[..8]);
    let o = run(&w, &sha, "ff", &[&ack]);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert_eq!(git(&w.origin(), &["rev-parse", "main"]), sha);
    let audit = fs::read_to_string(w.root().join("audit/AUDIT.log")).unwrap();
    assert!(audit.contains("proof=advisor-rows-unproven"), "{audit}");
    assert!(audit.contains("=version_only"), "{audit}");
}

#[test]
fn ff_and_tag_sets_no_tag_without_a_grant_and_sets_it_with_one() {
    let (w, sha) = ready();
    allow_rows(&w);
    grant(&w, &sha, "YES to land ff, no tag");
    let o = run(&w, &sha, "ff-and-tag", &[]);
    assert_eq!(stopped_at(&o), "red tag", "{}", o.line());
    assert_eq!(git(&w.origin(), &["tag", "-l"]), "");
    let (w, sha) = ready();
    allow_rows(&w);
    grant(
        &w,
        &sha,
        "YES to land ff and YES to TAG v0.0.9 at exactly this head",
    );
    let o = run(&w, &sha, "ff-and-tag", &[]);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert_eq!(git(&w.origin(), &["rev-parse", "v0.0.9^{commit}"]), sha);
}

#[test]
fn without_its_line_in_verdict_reach_rows_move_nothing() {
    let (w, sha) = ready();
    let before = git(&w.origin(), &["rev-parse", "main"]);
    grant(&w, &sha, "YES to land ff and YES to TAG v0.0.9");
    let o = run(&w, &sha, "ff", &[]);
    assert_eq!(
        stopped_at(&o),
        "halt merge-ff verdict-reach",
        "{}",
        o.line()
    );
    assert_eq!(git(&w.origin(), &["rev-parse", "main"]), before);
}
