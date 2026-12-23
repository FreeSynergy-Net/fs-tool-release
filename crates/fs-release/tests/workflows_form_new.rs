//! Pattern: none (test). The flow `form-new` (new or extended form in `forms.txt`): order of the steps, existing first, the reader check with the mutant, the version
//! only NAMED (no tag), the Opus review per bundle, the notation `name@x.y.z`, and the copy block rule. Each rule has a counter-test on a changed copy.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{in_order, read, step_body};

fn form_flow_is_sound(text: &str) -> bool {
    let order = [
        "existing-check",
        "existing-check-check",
        "existing-check-again",
        "existing-switch",
        "draft-read",
        "forms-txt-change",
        "forms-txt-check",
        "forms-txt-again",
        "version-and-changelog",
        "counterpart",
        "opus-bundle-review",
        "opus-bundle-review-again",
        "report",
        "abort",
        "escalation",
    ];
    in_order(text, &order)
        && step_body(text, "existing-check").contains("origin/main")
        && step_body(text, "existing-check-again").contains("then: escalation")
        && step_body(text, "existing-check").contains("extend (bool")
        && step_body(text, "existing-switch").contains("$context.finding.extend")
        && step_body(text, "existing-switch")
            .contains("without-result:\n            then: escalation")
        && step_body(text, "forms-txt-change").contains("THREE-part")
        && step_body(text, "forms-txt-check").contains("`@1.0`")
        && step_body(text, "forms-txt-check").contains("MUTANT")
        && step_body(text, "forms-txt-again").contains(">= 3")
        && step_body(text, "version-and-changelog").contains("does NOT tag")
        && step_body(text, "version-and-changelog").contains("lifted: false")
        && step_body(text, "counterpart").contains("forms =")
        && step_body(text, "opus-bundle-review").contains("gate: opus-yes")
        && step_body(text, "opus-bundle-review-again").contains("then: escalation")
        && text.contains("[KOPIERBLOCK-OFFENE-SHELL]")
}

#[test]
fn form_neu_checks_existing_first_the_reader_and_names_the_version_without_a_tag() {
    assert!(form_flow_is_sound(&read("form-new")));
}

#[test]
fn form_neu_is_red_without_each_rule() {
    for (needle, what, edit) in [
        (
            "escalation",
            "a missing result may go on",
            ("then: escalation", "then: continue"),
        ),
        (
            "MUTANT",
            "no mutant in the reader check",
            ("MUTANT", "NOTE"),
        ),
        ("does NOT tag", "the flow may tag", ("does NOT tag", "tags")),
        (
            "gate: opus-yes",
            "no Opus review",
            ("gate: opus-yes", "gate: none"),
        ),
        (
            "erweitern",
            "the result of vorhanden-pruefen lacks the field the switch reads",
            ("extend (bool", "erweitert (bool"),
        ),
        (
            "without-result",
            "a missing result of the switch may go on",
            (
                "without-result:\n            then: escalation\n      metadata:\n        freesynergy.net:actor: machine\n        freesynergy.net:actor-type: Service\n        freesynergy.net:gate: none\n        freesynergy.net:kind: objective\n        freesynergy.net:summary: \"Control flow - `existing` without",
                "without-result:\n            then: continue\n      metadata:\n        freesynergy.net:actor: machine\n        freesynergy.net:actor-type: Service\n        freesynergy.net:gate: none\n        freesynergy.net:kind: objective\n        freesynergy.net:summary: \"Control flow - `existing` without",
            ),
        ),
        (
            "[KOPIERBLOCK-OFFENE-SHELL]",
            "no copy block rule",
            ("[KOPIERBLOCK-OFFENE-SHELL]", "[X]"),
        ),
    ] {
        let t = read("form-new").replace(edit.0, edit.1);
        assert!(!form_flow_is_sound(&t), "{needle}: {what}");
    }
}

#[test]
fn copy_block_rule_stands_in_the_flows_that_write_copy_blocks() {
    let rule = "NO `set -e`, NO `set -u`, NO `set -o pipefail`";
    assert!(read("form-new").contains(rule));
    assert!(read("upstream-request").contains(rule));
}
