//! Test of what the record says about the approval: the audit line and the run log of the publishing steps, and how a
//! line is read, also one from before there was a `proof=` field.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_release_chain::approval::SESSION_KIND;
use fs_release_chain::audit::proof_of;
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_tool_sys::outcome::Outcome;
use support::flow::all_green;
use support::{git, World};

fn approved_world() -> (World, String) {
    let w = World::new();
    let sha = w.head();
    w.approve(&sha, "JA");
    all_green(&w, &sha);
    (w, sha)
}

/// The run log the test runs write.
fn ledger_of(w: &World) -> Ledger {
    let t = w.target();
    Ledger::new(&t.state_dir, &t.version)
}

fn audit_of(w: &World) -> String {
    fs::read_to_string(w.root().join("audit/AUDIT.log")).unwrap()
}

#[test]
fn every_audit_line_and_run_log_entry_of_a_publication_names_the_kind() {
    let (w, sha) = approved_world();
    let o = w.run(Reach::Public);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    let text = audit_of(&w);
    assert_eq!(text.lines().count(), 12, "{text}");
    for line in text.lines() {
        // Appended at the end: the fields of the old form stay where they were.
        assert!(
            line.ends_with(" result=start proof=runner")
                || line.ends_with(" result=ok proof=runner"),
            "{line}"
        );
    }
    for step in ["push", "merge-ff", "tag", "release", "bump", "sign"] {
        let entry = ledger_of(&w)
            .last_ok(step, &sha)
            .unwrap_or_else(|| panic!("no run log entry for {step}"));
        assert_eq!(
            entry.data.get("proof").map(String::as_str),
            Some("runner"),
            "{step}"
        );
        assert!(!entry.data.contains_key("statement"), "{step}");
    }
}

#[test]
fn a_failed_publication_names_the_kind_too() {
    let (w, _) = approved_world();
    git(
        &w.work(),
        &["push", "--quiet", "origin", "main:refs/tags/v0.0.9"],
    );
    let names = ["gates", "approval", "push", "wait-ci", "merge-ff", "tag"];
    let o = w.run_names(Reach::Public, &names.map(String::from));
    assert!(matches!(o, Outcome::Red { .. }), "{}", o.line());
    let text = audit_of(&w);
    assert!(text.ends_with("result=red proof=runner\n"), "{text}");
    let entry = ledger_of(&w).entries().pop().unwrap();
    assert_eq!((entry.step.as_str(), entry.result.as_str()), ("tag", "red"));
    assert_eq!(entry.data.get("proof").map(String::as_str), Some("runner"));
}

#[test]
fn a_line_without_the_field_is_read_as_the_old_form_and_only_the_last_field_counts() {
    let old =
        "2026-11-12T01:00:00Z run=run1 repo=o/n sha=a approved=a step=push reach=public result=ok";
    assert_eq!(proof_of(old), "runner (old form)");
    assert_eq!(proof_of(&format!("{old} proof=runner")), "runner");
    let session = format!("{old} proof=session-unproven statement=b");
    assert_eq!(proof_of(&session), SESSION_KIND);
    let planted = "run=x proof=runner result=ok proof=session-unproven statement=b";
    assert_eq!(proof_of(planted), SESSION_KIND);
}
