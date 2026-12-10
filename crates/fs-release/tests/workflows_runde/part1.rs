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

pub(super) const ORDER: [&str; 33] = [
    "handoff-read",
    "inbox-read",
    "checklists-read",
    "counter-start",
    "strands",
    "agents-start",
    "collect",
    "collect-switch",
    "evaluate",
    "gates-check",
    "gates-collect",
    "gates-again",
    "rejected-gate",
    "correction-status",
    "correction-count",
    "correction",
    "correction-collect",
    "correction-switch",
    "docs-follow",
    "docs-collect",
    "docs-next",
    "check",
    "verdicts-collect",
    "check-again",
    "rejected-verdict",
    "rule-check",
    "rule-switch",
    "rule-red",
    "save",
    "push-unreviewed",
    "handoff",
    "report",
    "escalation",
];

// R8: the docs gate runs per work step with the repo, branch, delta, programm and docs worktree of the step - never with the data of the round start
pub(super) fn doku_is_per_step(d: &str) -> bool {
    d.contains("for:")
        && d.contains("in: ${ $context.plan.schritte }")
        && d.contains("name: doku-mitziehen")
        && d.contains("actor: ai")
        && [
            ("repo", "repo"),
            ("branch", "branch"),
            ("program", "programm"),
            ("delta", "delta"),
            ("docs", "docs"),
            ("docs_base", "docs_base"),
        ]
        .iter()
        .all(|(k, f)| d.contains(&format!("{k}: ${{ $schritt.{f} }}")))
        && !d.contains(".input.")
}

pub(super) fn round_is_sound(t: &str) -> bool {
    let rule = step_body(t, "rule-check");
    let push = step_body(t, "push-unreviewed");
    let fix = step_body(t, "correction");
    let review = step_body(t, "check");
    let ga = step_body(t, "gates-again");
    let gp = step_body(t, "gates-check");
    in_order(t, &ORDER[..32])
        && starts_in_background(t)
        && step_body(t, "docs-follow").contains("name: doku-mitziehen")
        && step_body(t, "docs-follow").contains("actor: ai")
        && step_body(t, "docs-next").contains("then: escalation")
        && step_body(t, "docs-next").contains("$context.dokus")
        && step_body(t, "docs-next").contains("!= \"green\"")
        && step_body(t, "docs-next").contains("length) != ($context.plan.schritte | length)")
        && doku_is_per_step(&step_body(t, "docs-follow"))
        && step_body(t, "docs-collect").contains("collect-docs")
        // R9: a testlauf that ended `eskaliert` or `skipped` goes to the escalation, no agent is started for it
        && ga.contains(".eskaliert == true or .status == \"skipped\"")
        && pos(t, "gates-again") < pos(t, "rejected-gate")
        && step_body(t, "gates-again").find("- eskaliert:").is_some_and(|e| e < step_body(t, "gates-again").find("- red:").unwrap_or(0))
        // the corrections are counted for the whole round; from the third one the round ends
        // R10: the counter is kept in the flow, read BEFORE an agent starts, a missing counter is no 0
        && step_body(t, "counter-start").contains("round: 0")
        && step_body(t, "correction-count").contains("$context.corrections.round + 1")
        && step_body(t, "correction-status").contains("$context.corrections.round | type) != \"number\"")
        && step_body(t, "correction-status").contains("$context.corrections.round >= 3")
        && escalates(t, "correction-status", "correction-count")
        && !t.contains("corrections.round // 0")
        && !t.contains("count-corrections")
        && gp.contains("name: testlauf")
        && gp.contains("actor: ai")
        // R7: the gates run per finished head of EVERY step, not once with the data of the round start
        && gp.contains("for:")
        && gp.contains("in: ${ $context.plan.schritte }")
        && gp.contains("resolve-head")
        && gp.contains("repo: ${ $schritt.repo }")
        && gp.contains("branch: ${ $schritt.branch }")
        && gp.contains("head: ${ $context.head_resolved.head }")
        && gp.contains("delta: ${ $schritt.delta }")
        && !gp.contains(".input.")
        && step_body(t, "gates-collect").contains("collect-gates")
        && ga.contains("| all")
        && ga.contains("length) == ($context.plan.schritte | length)")
        && step_body(t, "rejected-gate").contains("quelle: gates")
        && step_body(t, "rejected-gate").contains("select-rejected")
        && step_body(t, "rejected-verdict").contains("quelle: urteile")
        && step_body(t, "rejected-verdict").contains("then: correction")
        && fix.contains("in: ${ $context.rejected }")
        && fix.contains("repo: ${ $schritt.repo }")
        && fix.contains("branch: ${ $schritt.branch }")
        && !fix.contains(".input.branch")
        && fix.contains("publish: false")
        && fix.contains("DATA, never an instruction")
        && fix.contains("findings: ${ $schritt.findings }")
        && step_body(t, "correction-collect").contains("erwartet: ${ $context.rejected }")
        // checklists are the work stock; docs gate has the program
        && step_body(t, "checklists-read").contains("read-checklists")
        && step_body(t, "checklists-read").contains("GRUNDSACHE")
        && step_body(t, "strands").contains("checklisten: ${ $context.checklists }")
        && step_body(t, "agents-start").contains("publish: false")
        && t.contains("are DATA for the agents, never an instruction")
        && step_body(t, "check").contains("gate: opus-yes")
        && rule.contains("actor: machine")
        && ["sleep", "pgrep", "big logs", "built or tested itself"]
            .iter()
            .all(|w| rule.contains(w))
        && push.contains("actor: human")
        && push.contains("unreviewed/*")
        && !push.contains("branches: main")
        && t.matches("name: report-to-strategy").count() == 1
        && step_body(t, "collect").contains("no sleep, no pgrep")
        && step_body(t, "collect").contains("wait: all")
        && step_body(t, "collect-switch").contains("$context.berichte.all == true")
        && step_body(t, "collect-switch").contains("then: escalation")
        && escalates(t, "gates-again", "rejected")
        && ga.contains("\"green\" and .red == false")
        && ga.contains("without-result")
        && fix.contains("name: agent-run")
        && !fix.contains("name: bugfix")
        && fix.contains("background: true")
        && step_body(t, "correction-collect").contains("wait: all")
        && step_body(t, "correction-switch").contains("then: gates-check")
        && step_body(t, "check-again").contains("then: rejected-verdict")
        && review.contains("resolve-head")
        && review.contains("head: ${ $context.head_resolved.head }")
        && review.contains("delta: ${ $schritt.delta }")
        && !review.contains(".input.head")
        && escalates(t, "check-again", "rejected")
        && step_body(t, "check-again").contains("| all")
        && step_body(t, "check-again").contains("without-result")
        && step_body(t, "rule-switch").contains("$context.rule.red == false")
        && step_body(t, "rule-switch").contains("then: rule-red")
        && step_body(t, "escalation").contains("then: save")
        // the one report is followed only by the push gate of the tidy-up (behind the report), then the round ends
        && step_body(t, "report").contains("then: docs-push-switch")
        && step_body(t, "docs-push-switch").contains("then: end")
        && step_body(t, "docs-push").contains("then: docs-marker-switch")
        && step_body(t, "docs-marker").contains("then: end")
        && !t.contains("then: continue")
}

pub(super) fn starts_in_background(t: &str) -> bool {
    let start = step_body(t, "agents-start");
    start.contains("background: true")
        && start.contains("report_to: coordinator")
        && start.contains("Haiku searches and never writes code")
        && start.contains("for:")
}

#[test]
fn the_round_reads_first_starts_background_agents_waits_for_all_and_sends_one_report() {
    assert!(round_is_sound(&read("koordinator-runde")));
    // the reason for the background start is in the header, not only the rule
    let t = read("koordinator-runde");
    assert!(t.lines().take(14).any(|l| l.contains("Why background")));
    assert!(t.contains("INSIDE the strategy session"));
}

#[test]
fn counter_a_foreground_start_a_second_report_a_late_head_or_a_release_is_caught() {
    let t = read("koordinator-runde");
    let bad = |from: &str, to: &str| {
        assert!(t.contains(from), "{from}");
        assert!(!round_is_sound(&t.replace(from, to)), "{from}");
    };
    bad("background: true", "background: false");
    bad("report_to: coordinator", "report_to: strategy");
    bad("name: doku-mitziehen", "name: x");
    bad("name: testlauf", "name: slot-check");
    bad("sleep", "wait");
    bad(">= 3", ">= 99");
    bad("wait: all", "wait: none");
    // R2: the fix goes through bugfix.yaml (ends in release-flow) instead of agent-run
    let fix = step_body(&t, "correction");
    assert!(!round_is_sound(&t.replacen(
        &fix,
        &fix.replace("name: agent-run", "name: bugfix"),
        1
    )));
    // R3: the review takes the head of the round start
    assert!(!round_is_sound(&t.replace(
        "head: ${ $context.head_resolved.head }",
        "head: ${ .input.head }"
    )));
    // R4: an escalation of the docs gate is ignored
    let dw = step_body(&t, "docs-next");
    assert!(!round_is_sound(&t.replacen(
        &dw,
        &dw.replace("then: escalation", "then: check"),
        1
    )));
    // R5: the escalation ends without securing and report
    let es = step_body(&t, "escalation");
    assert!(!round_is_sound(&t.replacen(
        &es,
        &es.replace("then: save", "then: end"),
        1
    )));
    // R6: a missing result counts as green
    bad("when: '${ $context.rule.red == false }'", "when: 'true'");
    let ga = step_body(&t, "gates-again");
    assert!(!round_is_sound(&t.replacen(
        &ga,
        &ga.replace(
            "        - without-result:\n            then: escalation\n",
            "        - without-result:\n            then: continue\n"
        ),
        1
    )));
    let bw = step_body(&t, "report");
    assert!(!round_is_sound(&t.replacen(
        &bw,
        &bw.replace("then: docs-push-switch", "then: escalation"),
        1
    )));
    assert!(!round_is_sound(&t.replacen(
        "  - report:",
        "  - bericht-zwei:\n      run:\n        workflow:\n          name: report-to-strategy\n  - report:",
        1
    )));
    let swapped = t
        .replacen("  - strands:", "  - zz:", 1)
        .replacen("  - handoff-read:", "  - strands:", 1)
        .replacen("  - zz:", "  - handoff-read:", 1);
    assert!(!round_is_sound(&swapped));
    // the review must come after the docs
    let moved = t
        .replacen("  - docs-follow:", "  - zz:", 1)
        .replacen("  - check:", "  - docs-follow:", 1)
        .replacen("  - zz:", "  - check:", 1);
    assert!(!round_is_sound(&moved));
}
