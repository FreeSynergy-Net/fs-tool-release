//! Pattern: none (test). The style gate of the theme bridge: in `frontend-rebuild` the order is contract (`bruecke`, `alle-stile-erweitern`),
//! completeness, then `zwei-stile`, all before `convert` (the replacement of painted copies); `frontend-round` saves a style
//! (`stil-sichern`) and checks completeness. Each rule has a counter-test on a changed copy.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{assert_red, read, step_body, step_names};

fn position(text: &str, step: &str) -> usize {
    step_names(text)
        .iter()
        .position(|n| n == step)
        .unwrap_or_else(|| panic!("no step {step}"))
}

fn swapped(text: &str, a: &str, b: &str) -> String {
    text.replacen(&format!("  - {a}:"), "  - zz-tmp:", 1)
        .replacen(&format!("  - {b}:"), &format!("  - {a}:"), 1)
        .replacen("  - zz-tmp:", &format!("  - {b}:"), 1)
}

fn gate_before_convert(text: &str) -> bool {
    let order = [
        "assign",
        "bridge",
        "all-styles-extend",
        "style-completeness",
        "complete-again",
        "two-styles",
        "two-styles-again",
        "convert",
    ];
    order
        .windows(2)
        .all(|w| position(text, w[0]) < position(text, w[1]))
        && ["style-completeness", "two-styles"].iter().all(|s| {
            let b = step_body(text, s);
            b.contains("actor: machine") && b.contains("kind: objective") && b.contains("call: ")
        })
        && step_body(text, "two-styles").contains("scripts/zwei-stile")
        && step_body(text, "two-styles").contains("content")
        && step_body(text, "style-completeness").contains("scripts/stil-vollstaendigkeit")
        && step_body(text, "all-styles-extend").contains("new version of the theme contract")
        && step_body(text, "bridge").contains("actor: ai")
}

#[test]
fn frontend_rebuild_has_the_style_gate_before_the_replacement() {
    assert!(gate_before_convert(&read("frontend-rebuild")));
}

#[test]
fn counter_gate_after_convert_or_by_the_agent_is_caught() {
    let text = read("frontend-rebuild");
    assert!(!gate_before_convert(&swapped(
        &text,
        "two-styles",
        "convert"
    )));
    assert!(!gate_before_convert(&swapped(
        &text,
        "style-completeness",
        "two-styles"
    )));
    let ai = text.replacen(
        "  - two-styles:\n      call: two-styles:0.0.18@fs\n      with:\n        group: ${ .input.group }\n      export:\n        as: '${ $context + { stile2: . } }'\n      metadata:\n        freesynergy.net:actor: machine",
        "  - two-styles:\n      call: two-styles:0.0.18@fs\n      with:\n        group: ${ .input.group }\n      export:\n        as: '${ $context + { stile2: . } }'\n      metadata:\n        freesynergy.net:actor: ai",
        1,
    );
    assert_ne!(ai, text);
    assert!(!gate_before_convert(&ai));
}

#[test]
fn the_jumps_back_of_the_style_gate_are_switch_with_then() {
    let u = read("frontend-rebuild");
    for (step, target) in [
        ("complete-again", "then: all-styles-extend"),
        ("two-styles-again", "then: bridge"),
    ] {
        let b = step_body(&u, step);
        assert!(b.contains("switch:") && b.contains(target) && b.contains("actor: machine"));
    }
    let r = step_body(&read("frontend-round"), "style-save-again");
    assert!(r.contains("then: style-save") && r.contains("then: style-escalation"));
    assert!(r.contains(">= 3"));
}

#[test]
fn counter_a_jump_of_the_style_gate_to_a_missing_step_is_red() {
    assert_red("frontend-rebuild", "no step of this flow", |t| {
        t.replacen("then: all-styles-extend", "then: alle-stile", 1)
    });
    assert_red("frontend-round", "no step of this flow", |t| {
        t.replacen("then: style-save\n", "then: stil-sichen\n", 1)
    });
}

fn style_saved_and_complete(text: &str) -> bool {
    let save = step_body(text, "style-save");
    [
        "style-analysis",
        "style-check",
        "style-again",
        "style-save",
        "style-save-check",
        "style-completeness",
        "style-save-again",
        "images",
    ]
    .windows(2)
    .all(|w| position(text, w[0]) < position(text, w[1]))
        && save.contains("actor: ai")
        && save.contains("English name")
        && save.contains("licence")
        && save.contains("ADR 0013")
        && save.contains("EVERY block")
        && step_body(text, "style-save-check").contains("actor: machine")
        && step_body(text, "style-completeness").contains("actor: machine")
        && step_body(text, "style-completeness").contains("scripts/stil-vollstaendigkeit")
        && step_body(text, "style-completeness").contains("self test")
}

#[test]
fn frontend_round_saves_the_style_and_checks_it_is_complete() {
    assert!(style_saved_and_complete(&read("frontend-round")));
}

#[test]
fn counter_style_save_without_licence_or_after_images_is_caught() {
    let text = read("frontend-round");
    assert!(!style_saved_and_complete(
        &text.replace("licence", "origin")
    ));
    assert!(!style_saved_and_complete(&swapped(
        &text,
        "style-save",
        "images"
    )));
    let by_ai = text.replacen(
        "  - style-completeness:\n      call: style-completeness:0.0.18@fs\n      with:\n        contract: ${ .input.contract }\n      export:\n        as: '${ $context + { complete: . } }'\n      metadata:\n        freesynergy.net:actor: machine",
        "  - style-completeness:\n      call: style-completeness:0.0.18@fs\n      with:\n        contract: ${ .input.contract }\n      export:\n        as: '${ $context + { complete: . } }'\n      metadata:\n        freesynergy.net:actor: ai",
        1,
    );
    assert_ne!(by_ai, text);
    assert!(!style_saved_and_complete(&by_ai));
}
