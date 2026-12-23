//! Pattern: none (test). Structure of `base-version.yaml` (rules of 17 Nov.): placeholder rule, version rule, picture verdict by the
//! strategy with the `accepted` gate before the catalog proposal, `was_kommt` from `feature-list`, release lock by `art`, lessons
//! and pre-tag check. Each rule has a counter-test.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{in_order, read, step_body, step_names};

fn has(text: &str, step: &str, phrases: &[&str]) -> bool {
    let body = step_body(text, step);
    phrases.iter().all(|p| body.contains(p))
}

/// `picture-ok` is done by the strategy (an AI actor, no human gate) and gets `dossier` and `waechter`.
fn picture_by_strategy(text: &str) -> bool {
    let body = step_body(text, "picture-ok");
    body.contains("freesynergy.net:actor: ai")
        && !body.contains("freesynergy.net:actor: human")
        && body.contains("dossier: ${ .input.dossier }")
        && body.contains("guard: ${ $context.guard }")
}

/// Only `accepted == true` goes on, and the gate sits between `picture-ok` and `katalog-vorschlag`.
fn accepted_gate(text: &str) -> bool {
    let body = step_body(text, "picture-switch");
    body.contains("$context.verdict.accepted == true")
        && body.contains("then: picture-escalation")
        && in_order(text, &["picture-ok", "picture-switch", "catalog-proposal"])
}

#[test]
fn placeholder_rule_is_in_window_and_summary() {
    let t = read("base-version");
    for step in ["window", "summary"] {
        assert!(has(&t, step, &["provisional", "gaps"]), "{step}");
    }
    assert!(step_body(&t, "window").contains("nearest EXISTING component"));
    assert!(!t.contains("or placeholder"), "no PNG placeholder");
    let weak = t.replace("nearest EXISTING component", "grey box");
    assert!(!step_body(&weak, "window").contains("nearest EXISTING component"));
}

#[test]
fn versions_may_jump_and_version_is_tag() {
    let t = read("base-version");
    assert!(t.contains("may currently JUMP") && t.contains("version = tag"));
    assert!(has(&t, "summary", &["may currently jump", "version = tag"]));
}

#[test]
fn picture_verdict_is_the_strategys_and_gated_on_accepted() {
    let t = read("base-version");
    assert!(picture_by_strategy(&t) && accepted_gate(&t));
    let human = t.replacen(
        "freesynergy.net:actor: ai\n        freesynergy.net:actor-type: Service\n        freesynergy.net:bot-seat: base-version.picture-ok\n        freesynergy.net:gate: none\n        freesynergy.net:kind: subjective",
        "freesynergy.net:actor: human\n        freesynergy.net:actor-type: Person\n        freesynergy.net:gate: bild-ok\n        freesynergy.net:kind: subjective",
        1,
    );
    // The mutation must really change the text (ADR 0105 d8: AI steps carry actor-type Service + bot-seat).
    assert_ne!(
        human, t,
        "mutation did not apply: step metadata layout changed"
    );
    assert!(!picture_by_strategy(&human));
    let no_gate = t.replace("then: picture-escalation", "then: continue");
    assert!(!accepted_gate(&no_gate));
    assert!(step_names(&t).contains(&"picture-escalation".to_string()));
}

#[test]
fn was_kommt_comes_from_the_feature_list_only() {
    let t = read("base-version");
    assert!(!t.contains(".input.was_kommt"), "no own input");
    assert!(t.contains("was_kommt: ${ $context.features.was_kommt }"));
    assert!(in_order(&t, &["feature-list", "window", "summary"]));
}

#[test]
fn release_lock_by_art_and_pre_tag() {
    let t = read("base-version");
    assert!(t.contains("release_free") && t.contains("draft contract"));
    assert!(has(&t, "release-lock", &["kind", "base-version"]));
    assert!(in_order(
        &t,
        &["release-lock", "pre-tag", "pre-tag-switch", "release"]
    ));
    assert!(has(
        &t,
        "pre-tag",
        &["ALL workflows", "NO tag with an open condition"]
    ));
    assert!(has(&t, "release", &["ff-and-tag", "release_free"]));
    let weak = t.replace("NO tag with an open condition", "a tag");
    assert!(!has(&weak, "pre-tag", &["NO tag with an open condition"]));
}

#[test]
fn lessons_are_a_mandatory_step_before_the_gates() {
    let t = read("base-version");
    assert!(in_order(&t, &["binary-test", "lessons-check", "gates"]));
    let phrases = [
        "CONTRACT_VERSION",
        "CapabilityList",
        "@v0.0.10",
        "env -i",
        "$auto",
        "compare=",
        "ETXTBSY",
        "Windows/macOS follow",
        "message_key()",
        "create_private",
    ];
    assert!(has(&t, "lessons-check", &phrases));
    assert!(step_body(&t, "gates-again").contains("$context.lessons.red"));
    let weak = t.replace("ETXTBSY", "x");
    assert!(!has(&weak, "lessons-check", &phrases));
}

const LOCK_WHEN: &str =
    "when: '${ .input.kind != \"base-version\" and $context.contracted.lock != true }'\n            then: end";
const SWITCH_WHEN: &str = "when: '${ $context.pre_tag.red != false }'\n            then: end";
const MANDATORY: &str = "is MANDATORY before the first FEATURE release";

/// The release lock, the pre-tag switch, the mandatory sentence in the head and the green exit of `gates-again`, word for word.
fn lock_lines(text: &str) -> bool {
    step_body(text, "release-lock").contains(LOCK_WHEN)
        && step_body(text, "pre-tag-switch").contains(SWITCH_WHEN)
        && text.contains(MANDATORY)
        && step_body(text, "gates-again").contains("- green:\n            then: continue")
}

#[test]
fn lock_and_pre_tag_lines_are_word_for_word() {
    let t = read("base-version");
    assert!(lock_lines(&t));
    for (from, to) in [
        (
            "when: '${ .input.kind != \"base-version\" and $context.contracted.lock != true }'",
            "when: '${ $context.contracted.lock != true }'",
        ),
        (LOCK_WHEN, "when: ${ false }\n            then: end"),
        (MANDATORY, "is optional"),
        (SWITCH_WHEN, "when: ${ false }\n            then: end"),
        (
            "- green:\n            then: continue",
            "- green:\n            then: release",
        ),
    ] {
        assert!(!lock_lines(&t.replacen(from, to, 1)), "{to}");
    }
}

/// A loop with a counter: from the third round it goes to `grundfassung-eskalation`, which ends.
fn loops_count(text: &str) -> bool {
    let ends = step_body(text, "base-version-escalation").contains("then: end");
    let gates = step_body(text, "gates-again");
    let bild = step_body(text, "picture-switch");
    ends && gates.contains("- runden:")
        && gates.contains("(($context.gates.round // 0) >= 3")
        && gates.contains("then: base-version-escalation")
        && bild
            .contains("$context.verdict.accepted == false and ($context.picture_round.n // 0) >= 3")
        && bild.contains("then: base-version-escalation")
}

#[test]
fn loops_have_a_round_counter_and_escalate() {
    let t = read("base-version");
    assert!(loops_count(&t));
    assert!(!loops_count(
        &t.replace("($context.picture_round.n // 0) >= 3", "false")
    ));
    assert!(!loops_count(
        &t.replace("(($context.gates.round // 0) >= 3", "((false")
    ));
    let (head, tail) = t.split_once("  - base-version-escalation:\n").unwrap();
    let open = format!(
        "{head}  - base-version-escalation:\n{}",
        tail.replace("then: end", "then: gates")
    );
    assert!(!loops_count(&open));
}

#[test]
fn no_stale_texts() {
    let t = read("base-version");
    assert!(!t.contains("not yet in main"));
    assert!(!t.contains("v0.0.1 WITHOUT"));
    assert!(!t.contains("Same release package"));
    assert!(has(
        &t,
        "frontend-crate",
        &["Own package `fs-<programm>-<frontend>` in the same release (deb/rpm)"]
    ));
    assert!(step_body(&t, "release-lock").contains("v0.0.x"));
}

/// Every `runde` read in a `runden` branch is set or carried by a step.
fn counters_are_carried(text: &str) -> bool {
    let carried = |step: &str| step_body(text, step).contains("Carries red and round");
    let gates = ["gates", "binary-test", "lessons-check"]
        .iter()
        .all(|s| carried(s));
    let again = step_body(text, "gates-again");
    let reads = again.contains("$context.gates.round")
        && again.contains("$context.binary.round")
        && again.contains("$context.lessons.round");
    let names = step_names(text);
    let counts = ["picture-start", "picture-count"]
        .iter()
        .all(|s| names.contains(&(*s).to_string()))
        && step_body(text, "picture-count").contains("n: ${ ($context.picture_round.n // 0) + 1 }")
        && step_body(text, "picture-count").contains("export:")
        && in_order(
            text,
            &[
                "picture-start",
                "window",
                "picture-ok",
                "picture-count",
                "picture-switch",
            ],
        );
    gates && reads && counts && !text.contains("$context.verdict.round")
}

#[test]
fn round_counters_are_really_carried() {
    let t = read("base-version");
    assert!(counters_are_carried(&t));
    for step in ["gates", "binary-test", "lessons-check"] {
        let (head, tail) = t.split_once(&format!("  - {step}:\n")).unwrap();
        let weak = format!(
            "{head}  - {step}:\n{}",
            tail.replacen("Carries red and round", "Carries red", 1)
        );
        assert!(!counters_are_carried(&weak), "{step}");
    }
    assert!(!counters_are_carried(
        &t.replace("($context.picture_round.n // 0) + 1", "0")
    ));
    assert!(!counters_are_carried(
        &t.replace("  - picture-count:", "  - bild-zaehlen-aus:")
    ));
}

/// In both loops the branch `runden` stands BEFORE the branch it would otherwise be shadowed by.
fn runden_first(text: &str) -> bool {
    let before = |step: &str, other: &str| {
        let b = step_body(text, step);
        matches!((b.find("- runden:"), b.find(other)), (Some(a), Some(c)) if a < c)
    };
    before("gates-again", "- red:") && before("picture-switch", "- not-accepted:")
}

#[test]
fn runden_branch_comes_before_red_and_not_accepted() {
    let t = read("base-version");
    assert!(runden_first(&t));
    for (step, a, b) in [
        ("gates-again", "- runden:", "- red:"),
        ("picture-switch", "- runden:", "- not-accepted:"),
    ] {
        let body = step_body(&t, step);
        let from = body.find(a).unwrap();
        let to = body.find(b).unwrap();
        let (first, rest) = (body[from..to].to_string(), body[to..].to_string());
        let rest_end = rest.find("      metadata:").unwrap();
        let swapped = format!(
            "{}{}{}{}",
            &body[..from],
            &rest[..rest_end],
            first,
            &rest[rest_end..]
        );
        let mutated = t.replacen(&body, &swapped, 1);
        assert!(!runden_first(&mutated), "{step}");
    }
}
