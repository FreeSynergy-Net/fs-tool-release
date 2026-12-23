//! Pattern: none (test). Wiring of `docs-cleanup` and its callers: the mark lies outside the checkout, the branch name carries date and time,
//! `stock` gets the retired list, no push inside the tidy-up, only `escalated` stops the callers, `befunde_offen` is a message, the push gate comes after the report.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{in_order, read, step_body, step_names};

fn tidy_is_sound(t: &str) -> bool {
    let names = step_names(t);
    !t.contains(".fs/")
        && t.contains("freesynergy/doku-aufraeumen/<repo>.marke")
        && step_body(t, "stock").contains("retired: ${ .input.retired }")
        && !names.iter().any(|n| n == "push")
        && !t.contains("call: push-unreviewed")
        && step_body(t, "done").contains("push_open: true")
        && step_body(t, "findings-open").contains("actor: machine")
        && step_body(t, "findings-open").contains("gate: none")
        && step_body(t, "skipped").contains("eskaliert: false")
        && step_body(t, "switch").contains("then: skipped")
        && t.contains("YYYYMMDD-HHMM")
        // the mark is not set on the green path before the push: no `marke` step between the check and `fertig`
        && !names.iter().any(|n| n == "marke" || n == "marke-opus" || n == "marke-weiche")
        && step_body(t, "next").contains("then: done")
        && step_body(t, "done").contains("marker_head:")
        && step_body(t, "done").contains("marker_opus:")
}

fn callers_are_sound(release: &str, runde: &str) -> bool {
    let weiter = step_body(release, "cleanup-next");
    release.contains("%Y%m%d-%H%M")
        && runde.contains("%Y%m%d-%H%M")
        && weiter.contains("status == \"escalated\"")
        && !weiter.contains("!= \"green\"")
        && in_order(
            runde,
            &["report", "docs-push-switch", "docs-push", "escalation"],
        )
        && step_body(runde, "report").contains("then: docs-push-switch")
        && step_body(runde, "docs-push").contains("gate: strategy-ok")
        && step_body(runde, "docs-push").contains("actor: human")
        && in_order(runde, &["docs-push", "docs-marker-switch", "docs-marker"])
        && step_body(runde, "docs-push").contains("then: docs-marker-switch")
        && step_body(runde, "docs-marker-switch").contains("push.ok == true")
        && step_body(runde, "docs-marker").contains("--write-marker")
        && step_body(runde, "docs-push-switch").contains("push_open == true")
}

#[test]
fn the_tidy_up_keeps_the_mark_outside_and_does_not_push() {
    assert!(tidy_is_sound(&read("docs-cleanup")));
}

#[test]
fn the_callers_only_stop_on_escalated_and_push_behind_the_report() {
    assert!(callers_are_sound(
        &read("release-flow"),
        &read("coordinator-round")
    ));
}

#[test]
fn counter_a_mark_in_the_checkout_a_push_step_a_human_message_or_a_missing_retired_list_is_caught()
{
    let t = read("docs-cleanup");
    assert!(!tidy_is_sound(
        &t.replace("freesynergy/doku-aufraeumen/<repo>.marke", ".fs/x")
    ));
    assert!(!tidy_is_sound(
        &t.replace("retired: ${ .input.retired }", "")
    ));
    assert!(!tidy_is_sound(&t.replacen(
        "  - done:",
        "  - push:\n      call: x\n  - done:",
        1
    )));
    let b = step_body(&t, "findings-open");
    assert!(!tidy_is_sound(&t.replacen(
        &b,
        &b.replace("actor: machine", "actor: human"),
        1
    )));
    assert!(!tidy_is_sound(
        &t.replace("then: skipped", "then: escalation")
    ));
    assert!(!tidy_is_sound(&t.replace("YYYYMMDD-HHMM", "YYYY-MM-DD")));
    // the mark moved before the push again: the green check leads to a `marke` step
    assert!(!tidy_is_sound(&t.replacen(
        "  - done:",
        "  - marke:\n      run:\n        script: x\n  - done:",
        1
    )));
    assert!(!tidy_is_sound(&t.replace("marker_head:", "head:")));
}

#[test]
fn counter_a_stop_on_not_green_a_date_only_branch_or_a_push_before_the_report_is_caught() {
    let (r, k) = (read("release-flow"), read("coordinator-round"));
    assert!(!callers_are_sound(
        &r.replace("status == \"escalated\"", "status != \"green\""),
        &k
    ));
    assert!(!callers_are_sound(
        &r.replace("%Y%m%d-%H%M", "%Y-%m-%d"),
        &k
    ));
    assert!(!callers_are_sound(
        &r,
        &k.replace("then: docs-push-switch", "then: end")
    ));
    assert!(!callers_are_sound(
        &r,
        &k.replacen("gate: strategy-ok", "gate: none", 1)
    ));
}
