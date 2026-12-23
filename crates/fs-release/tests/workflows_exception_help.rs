//! Pattern: none (test). Workflow maintenance run 9: the flow `exception-talk` (no agent decides an exception alone, no `[[exception]]` without `talk`), the step `doku-hilfe`
//! (a `lift` rename is NOT part of it). Each rule has a counter-test on a changed copy.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::flowcheck::{broken, starts_with_card, with_checks};
use support::workflows::{in_order, read, step_body, step_names};

fn exception_ok(t: &str) -> bool {
    let order = [
        "card",
        "prepare",
        "talk",
        "talk-switch",
        "module-create",
        "record",
        "report",
        "escalation",
    ];
    let talk = step_body(t, "talk");
    let weiche = step_body(t, "talk-switch");
    in_order(t, &order)
        && starts_with_card(t)
        && with_checks(t, &[("prepare", "prepare"), ("record", "record")])
        && talk.contains("freesynergy.net:actor: human")
        && talk.contains("freesynergy.net:gate: human")
        && talk.contains("call: talk:")
        && weiche.contains("decision == null")
        && weiche.contains("then: escalation")
        && step_body(t, "module-create").contains("name: module-new")
        && step_body(t, "record").contains("talk: ${ $context.protokoll.path }")
        && step_body(t, "record-check").contains("without `talk` is red")
        && step_body(t, "prepare-check").contains("at least 2 alternatives")
        // no step but the conversation (and the escalation to the person) is a human gate: no AI or machine step decides
        && step_names(t).iter().all(|n| n == "talk" || n == "escalation" || !step_body(t, n).contains("gate: human"))
}

#[test]
fn exception_talk_is_sound_and_no_agent_decides_alone() {
    assert!(exception_ok(&read("exception-talk")));
}

#[test]
fn counter_exception_talk_agent_talk_missing_talk_and_decision_less_run_are_caught() {
    let t = read("exception-talk");
    let talk = step_body(&t, "talk");
    assert!(broken(
        exception_ok,
        &t.replace(&talk, &talk.replace("actor: human", "actor: ai"))
    ));
    assert!(broken(
        exception_ok,
        &t.replace(&talk, &talk.replace("gate: human", "gate: none"))
    ));
    assert!(broken(
        exception_ok,
        &t.replace("talk: ${ $context.protokoll.path }", "")
    ));
    assert!(broken(
        exception_ok,
        &t.replace("without `talk` is red", "is fine")
    ));
    assert!(broken(
        exception_ok,
        &t.replace("decision == null", "decision == \"x\"")
    ));
    assert!(broken(
        exception_ok,
        &t.replace("  - talk-switch:", "  - gespraech-w:")
    ));
}

fn help_ok(t: &str) -> bool {
    let b = step_body(t, "docs-help");
    in_order(t, &["docs-help", "docs-help-check", "docs-help-again"])
        && b.contains("program_page: ${ .input.program_page // (\"programs/apps/\"")
        && b.contains("help_marker")
        && b.contains("docs/en")
        && b.contains("docs/de")
        && b.contains("one source")
        && step_body(t, "docs-help-check").contains("BOTH languages")
        && step_body(t, "docs-help-again").contains(">= 3 }")
}

#[test]
fn docs_help_stands_in_module_new_scaffold_extract_and_base_version_after_its_anchor() {
    for f in ["module-new", "scaffold-extract", "base-version"] {
        assert!(help_ok(&read(f)), "{f}");
    }
    assert!(in_order(
        &read("base-version"),
        &["user-docs", "docs-help", "caller"]
    ));
    assert!(in_order(
        &read("module-new"),
        &["catalog-proposal-again", "docs-help", "report"]
    ));
    assert!(in_order(
        &read("scaffold-extract"),
        &["crate-scaffold-again", "docs-help", "sort-in"]
    ));
}

#[test]
fn counter_docs_help_input_languages_and_single_source_are_caught() {
    let t = read("module-new");
    assert!(broken(
        help_ok,
        &t.replace("program_page: ${ .input.program_page // ", "seite: ")
    ));
    assert!(broken(
        help_ok,
        &t.replace("BOTH languages", "one language")
    ));
    assert!(broken(help_ok, &t.replace("one source", "two sources")));
    assert!(broken(help_ok, &t.replace("`docs/de`", "x")));
    assert!(broken(
        help_ok,
        &t.replace("  - docs-help-check:", "  - doku-hilfe-x:")
    ));
}
