//! Pattern: none (test). Workflow maintenance run 9: the flows `module-new` and `kit-new`: existing first, user count, standard, checks with at most two repeats.
//! Each rule has a counter-test on a changed copy.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::flowcheck::{again_ok, broken, starts_with_card, with_checks};
use support::workflows::{in_order, read, step_body, step_names};

fn stop_on_hit_ok(t: &str) -> bool {
    in_order(
        t,
        &[
            "existing-check",
            "existing-switch",
            "user-check",
            "user-switch",
            "standard-check",
        ],
    ) && step_body(t, "existing-switch").contains("then: abort")
        && step_body(t, "user-switch").contains("then: abort")
        && step_names(t).contains(&"abort".to_string())
}

fn module_ok(t: &str) -> bool {
    let order = [
        "existing-check",
        "card",
        "user-check",
        "standard-check",
        "place",
        "communication",
        "description",
        "trait-review",
        "create",
        "catalog-proposal",
        "docs-help",
        "consumer-probe",
        "report",
        "abort",
        "escalation",
    ];
    in_order(t, &order)
        && starts_with_card(t)
        && stop_on_hit_ok(t)
        && with_checks(
            t,
            &[
                ("standard-check", "standard-check"),
                ("description", "description"),
                ("create", "create"),
                ("catalog-proposal", "catalog-proposal"),
                ("docs-help", "docs-help"),
                ("consumer-probe", "create"),
            ],
        )
        && step_body(t, "consumer-probe").contains("CONSUMER")
        && step_body(t, "consumer-probe").contains("without special rules")
        && again_ok(t, "trait-review-again", "description", "escalation")
        && step_body(t, "user-check").contains("at least 2 users")
        && step_body(t, "user-check").contains("at least 1")
        && step_body(t, "place").contains("crates.io")
        && step_body(t, "communication").contains("WebAssembly")
        && step_body(t, "catalog-proposal-check").contains("gen_catalog --check")
        && step_body(t, "trait-review").contains("call: trait-review-opus:")
        && !step_body(t, "trait-review").contains("name: trait-delta")
        && step_body(t, "catalog-proposal").contains("freesynergy.net:gate: strategy-ok")
}

#[test]
fn module_new_is_sound() {
    assert!(module_ok(&read("module-new")));
}

#[test]
fn counter_module_new_a_hit_that_does_not_abort_and_a_green_on_missing_result_are_caught() {
    let t = read("module-new");
    assert!(broken(
        module_ok,
        &t.replace("then: abort", "then: continue")
    ));
    assert!(broken(
        module_ok,
        &t.replace("at least 2 users", "one user")
    ));
    let again = step_body(&t, "description-again");
    let open_case = again.replace(
        "then: escalation\n      metadata",
        "then: continue\n      metadata",
    );
    assert_ne!(open_case, again);
    assert!(broken(module_ok, &t.replace(&again, &open_case)));
    assert!(broken(
        module_ok,
        &t.replace("\n  - place:\n", "\n  - ort-x:\n")
    ));
}

fn kit_ok(t: &str) -> bool {
    let order = [
        "existing-check",
        "card",
        "user-check",
        "standard-check",
        "description",
        "generate-plan",
        "approval-check",
        "trait-review",
        "report",
        "abort",
        "escalation",
    ];
    in_order(t, &order)
        && starts_with_card(t)
        && stop_on_hit_ok(t)
        && with_checks(
            t,
            &[
                ("standard-check", "standard-check"),
                ("description", "description"),
                ("generate-plan", "generate-plan"),
                ("approval-check", "approval-check"),
            ],
        )
        && again_ok(t, "trait-review-again", "description", "escalation")
        && step_body(t, "user-check").contains("at least 2 programs")
        && step_body(t, "generate-plan").contains("no JSON or blob column")
        && step_body(t, "approval-check").contains("ADR 0098 point 4.6")
}

#[test]
fn kit_new_is_sound() {
    assert!(kit_ok(&read("kit-new")));
}

#[test]
fn counter_kit_new_one_user_enough_or_a_blob_column_allowed_is_caught() {
    let t = read("kit-new");
    assert!(broken(
        kit_ok,
        &t.replace("at least 2 programs", "one program")
    ));
    assert!(broken(
        kit_ok,
        &t.replace("no JSON or blob column", "JSON columns are fine")
    ));
    assert!(broken(
        kit_ok,
        &t.replace("  - approval-check-check:", "  - freigabe-x:")
    ));
}
