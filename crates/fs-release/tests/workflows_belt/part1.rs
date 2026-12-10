use super::*;

pub(super) fn pos(text: &str, step: &str) -> usize {
    step_names(text)
        .iter()
        .position(|n| n == step)
        .unwrap_or_else(|| panic!("no step {step}"))
}

pub(super) fn in_order(text: &str, order: &[&str]) -> bool {
    let names = step_names(text);
    order.iter().all(|o| names.iter().any(|n| n == o))
        && order.windows(2).all(|w| pos(text, w[0]) < pos(text, w[1]))
}

pub(super) fn escalates(text: &str, again: &str, back: &str) -> bool {
    let b = step_body(text, again);
    b.contains("then: escalation") && b.contains(">= 3") && b.contains(&format!("then: {back}"))
}

/// A switch is strict when its green case needs an explicit `== false` / `== green` and a missing result goes to `eskalation`.
pub(super) fn strict(text: &str, step: &str, green_when: &str) -> bool {
    let b = step_body(text, step);
    b.contains(green_when) && b.contains("without-result:\n            then: escalation")
}

/// A3: the hash alone is readable by agents - the sender of the approval is checked at the event.
pub(super) fn sender_is_checked(t: &str) -> bool {
    let ok = step_body(t, "strategy-ok");
    ok.contains("approved: .")
        && step_body(t, "sender").contains("$context.approved.source")
        && step_body(t, "sender").contains("net.freesynergy.strategie")
        && step_body(t, "sender").contains("net.freesynergy.user")
        && step_body(t, "sender").contains("$context.approved.data.actor")
        && step_body(t, "sender").contains("== \"human\"")
        && step_body(t, "sender").contains("$context.approved.subject == $context.lock.sha256")
        && step_body(t, "sender").contains("then: stage-3")
        && step_body(t, "sender").contains("then: escalation")
}

/// A missing verdict of the review or of the pictures escalates; only the explicit answer goes on (G6).
pub(super) fn verdicts_are_read(t: &str) -> bool {
    step_body(t, "review-again").contains("$context.review.verdict == \"NEIN\"")
        && step_body(t, "review-again").contains("$context.review.verdict == \"JA\"")
        && step_body(t, "review-again").contains("without-result:\n            then: escalation")
        && !step_body(t, "review-again").contains("!= \"JA\"")
        && step_body(t, "pictures").contains("ours: ${ $context.images }")
        && step_body(t, "pictures").contains("picture: .")
        && step_body(t, "pictures-generate").contains("render-images")
        && step_body(t, "pictures-again").contains("$context.picture.accepted == true")
        && step_body(t, "pictures-again").contains("then: done")
        && step_body(t, "pictures-again").contains("$context.picture.accepted == false")
        && step_body(t, "pictures-again").contains("then: stage-3")
        && step_body(t, "pictures-again").contains("without-verdict:\n            then: escalation")
        && step_body(t, "review-again").contains("then: stage-3")
}

pub(super) fn belt_is_sound(t: &str) -> bool {
    let s1 = step_body(t, "stage-1");
    let s3 = step_body(t, "stage-3");
    let ok = step_body(t, "strategy-ok");
    let lock = step_body(t, "trait-lock");
    let ver = step_body(t, "trait-unchanged");
    let review = step_body(t, "review");
    in_order(
        t,
        &[
            "stage-1",
            "stage-1-check",
            "stage-1-again",
            "adr-search",
            "plan",
            "plan-check",
            "plan-again",
            "trait-lock",
            "strategy-ok",
            "sender",
            "stage-3",
            "trait-unchanged",
            "trait-again",
            "gates",
            "gates-again",
            "storage-check",
            "run-check",
            "stage-3-again",
            "docs-follow",
            "docs-next",
            "head-resolve",
            "review",
            "review-again",
            "pictures-generate",
            "pictures",
            "pictures-again",
            "done",
        ],
    ) && s1.contains("fork:")
        && s1.contains("dossier-docs")
        && s1.contains("research")
        && s1.contains("never code")
        && s3.contains("fork:")
        && s3.contains("core")
        && s3.contains("frontend")
        && s3.contains("ADR 0086")
        && s3.contains("block assignment")
        && ok.contains("actor: human")
        && ok.contains("gate: strategy-ok")
        && ok.contains("listen:")
        && ok.contains("subject: ${ $context.lock.sha256 }")
        && sender_is_checked(t)
        && step_body(t, "plan").contains("FIXED trait")
        && step_body(t, "plan").contains("gate: opus-yes")
        && lock.contains("read-only")
        && lock.contains("lock_dir")
        && lock.contains("outside every agent worktree")
        && ver.contains("expected: ${ $context.lock.sha256 }")
        && ver.contains("lock_dir")
        && ver.contains("never green")
        && ver.contains("actor: machine")
        && strict(t, "trait-again", "$context.traitcheck.red == false")
        && step_body(t, "trait-again").contains("then: plan")
        && step_body(t, "gates").contains("name: testlauf")
        && step_body(t, "gates").contains("actor: ai")
        && strict(t, "gates-again", "$context.gates.status == \"green\"")
        && step_body(t, "gates-again").contains("then: stage-3")
        && strict(
            t,
            "stage-3-again",
            "$context.storage.red == false and $context.run.red == false",
        )
        && step_body(t, "storage-check").contains("except `original`")
        && step_body(t, "docs-follow").contains("name: doku-mitziehen")
        && step_body(t, "docs-follow").contains("actor: ai")
        && step_body(t, "docs-next").contains("then: escalation")
        && review.contains("gate: opus-yes")
        && review.contains("head: ${ $context.head_resolved.head }")
        && review.contains("branch: ${ .input.branch }")
        && review.contains("delta: ${ .input.delta }")
        && !review.contains(".input.head")
        && verdicts_are_read(t)
        && step_body(t, "pictures").contains("name: picture-acceptance")
        && t.contains("\noutput:\n")
        && escalates(t, "stage-1-again", "stage-1")
        && escalates(t, "plan-again", "plan")
        && escalates(t, "stage-3-again", "stage-3")
        && escalates(t, "review-again", "stage-3")
}

#[test]
fn the_belt_locks_the_trait_before_the_approval_and_binds_the_approval_to_its_hash() {
    assert!(belt_is_sound(&read("programm-grundgeruest")));
}

#[test]
fn counter_a_belt_with_a_late_lock_a_loose_gate_or_a_review_before_the_docs_is_caught() {
    let t = read("programm-grundgeruest");
    let bad = |from: &str, to: &str| {
        assert!(t.contains(from), "{from}");
        assert!(!belt_is_sound(&t.replace(from, to)), "{from}");
    };
    bad("gate: strategy-ok", "gate: none");
    bad("subject: ${ $context.lock.sha256 }", "subject: plan");
    bad("expected: ${ $context.lock.sha256 }", "trait: x");
    bad("outside every agent worktree", "inside the worktree");
    bad(
        "head: ${ $context.head_resolved.head }",
        "head: ${ .input.head }",
    );
    bad("$context.gates.status == \"green\"", "true");
    bad("$context.traitcheck.red == false", "true");
    bad(
        "$context.storage.red == false and $context.run.red == false",
        "true",
    );
    bad("except `original`", "");
    bad(">= 3", ">= 99");
    bad("name: doku-mitziehen", "name: x");
    // A3: an approval of any sender with the right hash, or without `actor: human`
    bad("$context.approved.data.actor", "$context.approved.zz");
    bad("net.freesynergy.strategie", "net.freesynergy.agent");
    bad("net.freesynergy.user", "net.freesynergy.agent");
    bad("$context.approved.subject == $context.lock.sha256", "true");
    // G6: a picture verdict that is not read
    bad("$context.picture.accepted == true", "true");
    bad("ours: ${ $context.images }", "model: x");
    let by_ai = |step: &str, from: &str, to: &str| {
        let b = step_body(&t, step);
        t.replacen(&b, &b.replace(from, to), 1)
    };
    assert!(!belt_is_sound(&by_ai(
        "strategy-ok",
        "actor: human",
        "actor: ai"
    )));
    assert!(!belt_is_sound(&by_ai(
        "gates-again",
        "without-result:\n            then: escalation",
        "without-result:\n            then: storage-check"
    )));
    assert!(!belt_is_sound(&by_ai(
        "docs-next",
        "then: escalation",
        "then: head-resolve"
    )));
    assert!(!belt_is_sound(&by_ai(
        "pictures-again",
        "without-verdict:\n            then: escalation",
        "without-verdict:\n            then: done"
    )));
    assert!(!belt_is_sound(&by_ai(
        "pictures-again",
        "then: stage-3",
        "then: done"
    )));
    assert!(!belt_is_sound(&by_ai(
        "review-again",
        "without-result:\n            then: escalation",
        "without-result:\n            then: stage-3"
    )));
    assert!(!belt_is_sound(&by_ai(
        "sender",
        "        - fremd:\n            then: escalation",
        "        - fremd:\n            then: stage-3"
    )));
    assert!(!belt_is_sound(&t.replacen("fork:", "set:", 1)));
    let swap = |a: &str, b: &str| {
        t.replacen(&format!("  - {a}:"), "  - zz:", 1)
            .replacen(&format!("  - {b}:"), &format!("  - {a}:"), 1)
            .replacen("  - zz:", &format!("  - {b}:"), 1)
    };
    assert!(!belt_is_sound(&swap("trait-lock", "strategy-ok")));
    assert!(!belt_is_sound(&swap("docs-follow", "review")));
    assert!(!belt_is_sound(&swap("strategy-ok", "stage-3")));
    assert!(!belt_is_sound(&swap("pictures", "pictures-again")));
}
