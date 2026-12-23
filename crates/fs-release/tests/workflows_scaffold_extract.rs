//! Pattern: none (test). Workflow maintenance run 9: the flow `scaffold-extract`: order, check steps, no build before the unclear list, `talk` is a human step with gate user.
//! Each rule has a counter-test on a changed copy.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::flowcheck::{again_ok, broken, starts_with_card, with_checks};
use support::workflows::{in_order, read, step_body, step_names};

fn lift_ok(t: &str) -> bool {
    let order = [
        "existing-check",
        "card",
        "state",
        "trait-draft",
        "trait-review",
        "crate-scaffold",
        "docs-help",
        "sort-in",
        "unclear-list",
        "talk-prepare",
        "talk",
        "build-bundle",
        "report",
        "escalation",
    ];
    let talk = step_body(t, "talk");
    let sort = step_body(t, "sort-in");
    // the steps of THIS flow before the bundled build do not compile (no cargo, no build slot); the trait review is an own step and does not call `trait-delta`
    let before = step_names(t)
        .iter()
        .take_while(|n| *n != "build-bundle")
        .map(|n| step_body(t, n))
        .collect::<String>();
    in_order(t, &order)
        && starts_with_card(t)
        && with_checks(
            t,
            &[
                ("state", "state"),
                ("trait-draft", "trait-draft"),
                ("crate-scaffold", "crate-scaffold"),
                ("sort-in", "sort-in"),
                ("talk-prepare", "talk-prepare"),
                ("unclear-list", "unclear-list"),
                ("docs-help", "docs-help"),
            ],
        )
        && step_body(t, "trait-review").contains("call: trait-review-opus:")
        && step_body(t, "trait-review").contains("freesynergy.net:gate: opus-yes")
        && !step_body(t, "trait-review").contains("name: trait-delta")
        && step_body(t, "layer-switch").contains(".input.layer_done")
        && step_body(t, "report").contains("freesynergy.net:actor: machine")
        && again_ok(t, "trait-review-again", "trait-draft", "escalation")
        && sort.contains("Zunächst NICHT kompilieren (spart Slots)")
        && sort.contains("Herkunft: <repo>@<head>:<path>")
        && step_body(t, "trait-review").contains("NOT the flow `trait-delta`")
        && !sort.contains("cargo")
        && !before.contains("cargo")
        && !before.contains("build-slot")
        && talk.contains("freesynergy.net:actor: human")
        && talk.contains("freesynergy.net:gate: human")
        && step_body(t, "unclear-list-check").contains("UNKLAR-<crate>.md")
        && step_body(t, "build-bundle").contains("build-slot.sh")
        && step_body(t, "build-bundle").contains("GATE-PIPEFAIL")
        && step_body(t, "layer-switch").contains("build-bundle")
        && again_ok(t, "talk-again", "talk", "escalation")
}

#[test]
fn scaffold_extract_is_sound() {
    assert!(lift_ok(&read("scaffold-extract")));
}

#[test]
fn counter_scaffold_extract_a_build_before_the_unclear_list_a_machine_talk_or_a_skipped_check_are_caught(
) {
    let t = read("scaffold-extract");
    assert!(broken(
        lift_ok,
        &t.replace(
            "no compile, no test, no build call in this step",
            "run cargo test in this step"
        )
    ));
    assert!(broken(
        lift_ok,
        &t.replace("Zunächst NICHT kompilieren (spart Slots)", "")
    ));
    assert!(broken(
        lift_ok,
        &t.replace("call: sort-in-ai", "call: x\n      run: build-slot.sh")
    ));
    let talk = step_body(&t, "talk");
    assert!(broken(
        lift_ok,
        &t.replace(&talk, &talk.replace("gate: human", "gate: none"))
    ));
    assert!(broken(
        lift_ok,
        &t.replace(&talk, &talk.replace("actor: human", "actor: ai"))
    ));
    assert!(broken(
        lift_ok,
        &t.replace("  - sort-in-check:", "  - einsortieren-pruefen:")
    ));
    assert!(broken(
        lift_ok,
        &t.replace("then: trait-draft\n", "then: continue\n")
    ));
    assert!(broken(
        lift_ok,
        &t.replace("Herkunft: <repo>@<head>:<path>", "origin")
    ));
}
