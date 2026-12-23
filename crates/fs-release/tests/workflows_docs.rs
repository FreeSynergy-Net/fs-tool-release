//! Pattern: none (test). The rule docs-follow: the documentation moves with every change (sub-workflow `docs-follow`, a mandatory step in
//! `release-flow`, `program-new`, `upstream-update`, `rename`) and the flow `rename` (dry run without AI, approval before the GitHub
//! rename, name lock). Each rule has a counter-test on a changed copy; the two scripts run their own self tests.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{in_order, pos, read, step_body, step_names};

fn calls_docs_before(text: &str, later: &str) -> bool {
    let body = step_body(text, "docs-follow");
    body.contains("name: docs-follow")
        && body.contains("actor: ai")
        && body.contains("kind: objective")
        && body.contains("docs_followed: .")
        && pos(text, "docs-follow") < pos(text, later)
        && step_body(text, "docs-next").contains("$context.docs_followed.eskaliert == true")
        && step_body(text, "docs-next").contains("$context.docs_followed.status != \"green\"")
}

/// The docs main branch is pushed by a human step of the caller, only after `after` (the review, the approval, the merge of the code).
fn publishes_after(text: &str, after: &[&str]) -> bool {
    let b = step_body(text, "docs-publish");
    b.contains("name: publish-doc")
        && b.contains("actor: human")
        && b.contains("gate: human")
        && after
            .iter()
            .all(|a| pos(text, a) < pos(text, "docs-publish"))
}

fn gate_is_sound(text: &str) -> bool {
    let gate = step_body(text, "gate");
    let again = step_body(text, "gate-again");
    in_order(
        text,
        &[
            "search",
            "write",
            "docs-check",
            "head-resolve",
            "gate",
            "gate-again",
            "escalation",
        ],
    ) && gate.contains("actor: machine")
        && gate.contains("kind: objective")
        && gate.contains("docs-follow:0.0.18@fs")
        && gate.contains("docs_base")
        // R8': the gate measures the head of the agent's branch, resolved per step
        && gate.contains("head: ${ $context.head_resolved.head }")
        && step_body(text, "head-resolve").contains("resolve-head")
        && step_body(text, "head-resolve").contains("branch: ${ .input.branch")
        && gate.contains("proof_base: ${ .input.docs_base }")
        && gate.contains("program: ${ .input.program")
        && gate.contains("todo/checklisten/<programm>.md")
        && step_body(text, "write").contains("never delete a ticked item")
        && again.contains("then: escalation")
        && again.contains(">= 3")
        && again.contains("then: search")
        && step_body(text, "write").contains("actor: ai")
        && !text.contains("name: publish-doc")
        && again.contains("$context.docs_followed.status == \"green\"")
        && again.contains("$context.docs_followed.red == true")
        && again.contains("then: end")
        && again.contains("- skipped:")
        && step_body(text, "escalation").contains("eskaliert: true")
        && text.contains("\noutput:\n")
}

#[test]
fn the_sub_workflow_has_the_checks_a_red_loop_and_a_human_publish() {
    assert!(gate_is_sound(&read("docs-follow")));
}

#[test]
fn counter_a_gate_by_the_agent_or_without_escalation_is_caught() {
    let t = read("docs-follow");
    let by_ai = t.replacen("call: docs-follow:0.0.18@fs", "call: docs-ai:0.0.18@fs", 1);
    assert!(!gate_is_sound(&by_ai));
    assert!(!gate_is_sound(
        &t.replace("then: escalation", "then: continue")
    ));
    assert!(!gate_is_sound(&t.replace(">= 3", ">= 99")));
    // R8': no head binding (the gate would measure the checkout of the repo) is caught
    assert!(!gate_is_sound(
        &t.replace("head: ${ $context.head_resolved.head }", "zz: 1")
    ));
    assert!(!gate_is_sound(&t.replace(
        "call: resolve-head:0.0.18@fs",
        "call: other:0.0.18@fs"
    )));
    assert!(!gate_is_sound(
        &t.replace("proof_base: ${ .input.docs_base }", "zz: 1")
    ));
    // checklist rule: the gate without the program (no checklist check) or without the author's duty is caught
    assert!(!gate_is_sound(&t.replace(
        "        program: ${ .input.program",
        "        zz: ${ .input.program"
    )));
    assert!(!gate_is_sound(
        &t.replace("never delete a ticked item", "delete as you like")
    ));
    assert!(!gate_is_sound(&t.replace("then: search", "then: continue")));
    // B2: a skipped result (rc 2, no JSON) must not be green - the green case needs `status == "green"`, the default case escalates
    assert!(!gate_is_sound(
        &t.replace("$context.docs_followed.status == \"green\"", "true")
    ));
    assert!(!gate_is_sound(&t.replace("- skipped:", "- next:")));
    // B3: the publish step is not part of the sub-workflow
    let with_publish = t.replacen(
        "  - escalation:",
        "  - veroeffentlichen:\n      run:\n        workflow:\n          name: publish-doc\n  - escalation:",
        1,
    );
    assert!(!gate_is_sound(&with_publish));
}

#[test]
fn the_mandatory_step_is_in_every_release_workflow_before_the_review() {
    assert!(calls_docs_before(&read("release-flow"), "gates"));
    assert!(calls_docs_before(&read("release-flow"), "review-request"));
    // programm-neu has no own `doku` (it ran twice); the one `release` step runs release-flow with the docs inputs, and that flow has `doku`
    let pn = read("program-new");
    assert!(!step_names(&pn).contains(&"docs-follow".to_string()));
    let rel = step_body(&pn, "release");
    assert!(
        rel.contains("name: release-flow") && rel.contains("docs_base:") && rel.contains("allow:")
    );
    assert!(calls_docs_before(&read("upstream-update"), "head"));
    assert!(calls_docs_before(&read("upstream-update"), "review"));
    assert!(read("lift").contains("docs-follow"));
}

#[test]
fn the_docs_are_published_only_after_the_review_and_the_approval() {
    let flow = read("release-flow");
    assert!(publishes_after(
        &flow,
        &["review", "tag", "push", "main-ff"]
    ));
    let up = read("upstream-update");
    assert!(publishes_after(
        &up,
        &["review", "review-again", "tag", "push"]
    ));
    let rn = read("rename");
    assert!(publishes_after(
        &rn,
        &["review-again", "approval", "merge", "github-rename"]
    ));
    // counter-tests: the publish step moved before the review is caught
    let moved = flow
        .replacen("  - docs-publish:", "  - zz:", 1)
        .replacen("  - gates:", "  - docs-publish:", 1)
        .replacen("  - zz:", "  - gates:", 1);
    assert!(!publishes_after(
        &moved,
        &["review", "tag", "push", "main-ff"]
    ));
    let by_agent = flow.replacen("name: publish-doc", "name: other", 1);
    assert!(!publishes_after(&by_agent, &["review"]));
}

#[test]
fn upstream_update_has_a_resolved_head_a_caught_timeout_and_a_review_with_a_verdict() {
    let up = read("upstream-update");
    // K1: no `head` as input from step 1
    assert!(!up.contains(".input.head"));
    assert!(step_body(&up, "head").contains("In a run from step 1 there is no input `head`"));
    // K2: the timeout is caught and sends the flow to the escalation
    let wait = step_body(&up, "wait-build");
    assert!(wait.contains("try:") && wait.contains("catch:") && wait.contains("errors/timeout"));
    assert!(step_body(&up, "build-next").contains("then: upstream-escalation"));
    assert!(
        pos(&up, "wait-build") < pos(&up, "build-next")
            && pos(&up, "build-next") < pos(&up, "publish")
    );
    // K3: review.yaml returns verdict and runde, which review-again reads
    let rv = read("review");
    assert!(
        rv.contains("\noutput:\n")
            && rv.contains("verdict: $context.review.verdict")
            && rv.contains("round:")
    );
    assert!(step_body(&rv, "verdict").contains("export:"));
    assert!(step_body(&up, "review-again").contains("$context.review.verdict"));
}

#[test]
fn counter_a_caller_without_the_step_or_after_the_review_is_caught() {
    let flow = read("release-flow");
    let without = flow.replacen("name: docs-follow", "name: other", 1);
    assert!(!calls_docs_before(&without, "gates"));
    let up = read("upstream-update");
    let renamed = up.replacen("name: docs-follow", "name: other", 1);
    assert!(!calls_docs_before(&renamed, "head"));
}
