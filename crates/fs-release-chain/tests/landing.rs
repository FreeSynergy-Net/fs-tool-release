//! Test of the landing chains `ff` and `ff-and-tag` through the registry and the chain FILES, with local remotes and a fake
//! `gh` (nothing here touches GitHub). The mutants at the end turn the files around: every one has to be refused.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;

use fs_release_chain::chain::Chain;
use fs_release_chain::evidence;
use fs_release_chain::meta::Reach;
use fs_tool_sys::outcome::Outcome;
use landing::{chain_file, ready, release_answer, run, target};
use support::flow::stopped_at;
use support::git;

#[test]
fn ff_alone_moves_main_in_one_call_and_sets_no_tag() {
    let (w, sha) = ready();
    let (o, ledger) = run(&w, target(&w, &sha, false), Reach::Public, "ff");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert_eq!(git(&w.origin(), &["rev-parse", "main"]), sha);
    assert!(
        git(&w.origin(), &["tag", "-l"]).is_empty(),
        "ff sets no tag"
    );
    let ran: Vec<String> = ledger.entries().into_iter().map(|e| e.step).collect();
    assert_eq!(
        ran,
        [
            "head-ff",
            "identity",
            "approval",
            "full-run",
            "all-green",
            "merge-ff",
            "all-green-main"
        ]
    );
}

#[test]
fn ff_and_tag_runs_to_the_tag_and_leaves_one_evidence_block() {
    let (w, sha) = ready();
    let (o, ledger) = run(&w, target(&w, &sha, true), Reach::Public, "ff-and-tag");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert_eq!(o.code(), 0);
    assert_eq!(git(&w.origin(), &["rev-parse", "main"]), sha);
    assert_eq!(git(&w.origin(), &["rev-parse", "v0.0.9^{commit}"]), sha);
    let block = evidence::block(&ledger).expect("an evidence block");
    for want in [
        "EVIDENCE",
        "-- all-green:",
        "-- all-green-main:",
        "refs/tags/v0.0.9^{}",
    ] {
        assert!(block.contains(want), "{want} missing in {block}");
    }
    assert!(
        block.contains("refs/heads/main") && block.contains("refs/tags/v0.0.9^{}"),
        "{block}"
    );
}

#[test]
fn a_red_release_run_of_the_tag_is_red_and_named() {
    let (w, sha) = ready();
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff-and-tag");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    // The run of the tag starts after the tag: it is red when it is read.
    let rows = [(20, "release", "v0.0.9", "completed", "failure")];
    w.runs(landing::OURS, &support::run_json(&sha, &rows));
    let step = ["release-read".to_string()];
    let o = w.run_target(target(&w, &sha, true), Reach::Shared, &step);
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains("release-read"), "{}", o.line());
    assert!(o.line().contains("#20"), "{}", o.line());
}

#[test]
fn a_green_release_run_without_the_files_is_red() {
    let (w, sha) = ready();
    release_answer(&w, &["SHA256SUMS.txt", "SHA256SUMS.txt.asc"]);
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff-and-tag");
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains("lacks any package"), "{}", o.line());
}

#[test]
fn mutant_release_read_removed_is_refused() {
    let l = line("ff-and-tag", "release-read");
    let e = mutant("ff-and-tag", &format!("{l}\n"), "").unwrap_err();
    assert!(e.contains("release-read"), "{e}");
}

#[test]
fn the_first_tag_halts_without_first_chain_ok_and_goes_on_when_run_again() {
    let (w, sha) = ready();
    let (o, _) = run(&w, target(&w, &sha, false), Reach::Public, "ff-and-tag");
    assert_eq!(stopped_at(&o), "halt first-tag first-tag", "{}", o.line());
    assert_eq!(o.code(), 10);
    assert!(
        git(&w.origin(), &["tag", "-l"]).is_empty(),
        "no tag on a guess"
    );
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff-and-tag");
    assert!(
        matches!(o, Outcome::Done { .. }),
        "idempotent re-run: {}",
        o.line()
    );
    assert_eq!(git(&w.origin(), &["rev-parse", "v0.0.9^{commit}"]), sha);
}

#[test]
fn a_typed_verdict_without_the_runner_proof_stops_before_main_moves() {
    let (w, sha) = ready();
    w.handwritten(&sha);
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert_ne!(git(&w.origin(), &["rev-parse", "main"]), sha, "main stays");
}

#[test]
fn without_reach_public_the_chain_halts_at_merge_ff() {
    let (w, sha) = ready();
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Shared, "ff");
    assert_eq!(stopped_at(&o), "halt merge-ff reach-limit");
    assert_ne!(git(&w.origin(), &["rev-parse", "main"]), sha);
}

#[test]
fn a_head_that_is_not_the_named_one_is_red_at_head_ff() {
    let (w, sha) = ready();
    let mut t = target(&w, &sha, true);
    t.head = Some("0".repeat(40));
    let (o, _) = run(&w, t, Reach::Public, "ff");
    assert_eq!(stopped_at(&o), "red head-ff");
}

// ---- mutants: the chain file turned around ----

fn mutant(file: &str, from: &str, to: &str) -> Result<Chain, String> {
    let text = fs::read_to_string(chain_file(file)).unwrap();
    assert!(text.contains(from), "mutation does not apply: {from}");
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("m.chain.yaml");
    fs::write(&p, text.replacen(from, to, 1)).unwrap();
    Chain::load(&p)
}

fn line(file: &str, id: &str) -> String {
    fs::read_to_string(chain_file(file))
        .unwrap()
        .lines()
        .find(|l| l.contains(&format!("id: {id},")))
        .unwrap()
        .to_string()
}

#[test]
fn the_real_chain_files_are_accepted() {
    for f in ["ff", "ff-and-tag"] {
        Chain::load(&chain_file(f)).unwrap();
    }
}

#[test]
fn mutant_order_swapped_merge_ff_before_approval_is_refused() {
    let (a, m) = (line("ff", "approval"), line("ff", "merge-ff"));
    let text = fs::read_to_string(chain_file("ff"))
        .unwrap()
        .replace(&a, "@@")
        .replace(&m, &a)
        .replace("@@", &m);
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("m.yaml");
    fs::write(&p, text).unwrap();
    assert!(Chain::load(&p).unwrap_err().contains("merge-ff"));
}

#[test]
fn mutant_approval_removed_is_refused() {
    for f in ["ff", "ff-and-tag"] {
        let l = line(f, "approval");
        let e = mutant(f, &format!("{l}\n"), "").unwrap_err();
        assert!(e.contains("approval"), "{f}: {e}");
    }
}

#[test]
fn mutant_all_green_on_main_removed_is_refused() {
    let l = line("ff-and-tag", "all-green-main");
    let e = mutant("ff-and-tag", &format!("{l}\n"), "").unwrap_err();
    assert!(e.contains("all-green"), "{e}");
}

#[test]
fn mutant_first_tag_guard_removed_is_refused() {
    let l = line("ff-and-tag", "first-tag");
    let e = mutant("ff-and-tag", &format!("{l}\n"), "").unwrap_err();
    assert!(e.contains("first-tag"), "{e}");
}

#[test]
fn mutant_head_ff_removed_and_wrong_reach_are_refused() {
    let l = line("ff", "head-ff");
    assert!(mutant("ff", &format!("{l}\n"), "").is_err());
    let e = mutant(
        "ff",
        "call: fs.merge-ff,  risk: publish, reach: public",
        "call: fs.merge-ff,  risk: publish, reach: shared",
    )
    .unwrap_err();
    assert!(e.contains("merge-ff"), "{e}");
}

#[test]
fn the_binary_verifies_both_landing_chain_files_and_lists_their_commands() {
    for f in ["ff", "ff-and-tag"] {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_fs-release-chain"))
            .args(["verify", "--chain"])
            .arg(chain_file(f))
            .output()
            .unwrap();
        assert!(o.status.success(), "{f}");
    }
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_fs-release-chain"))
        .arg("list")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout);
    for c in [
        "head-ff",
        "identity",
        "version",
        "all-green",
        "first-tag",
        "ls-remote-proof",
    ] {
        assert!(text.contains(&format!("{c} risk=")), "{c}");
    }
}
