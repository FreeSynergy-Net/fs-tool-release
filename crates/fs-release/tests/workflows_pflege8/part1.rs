use super::*;

pub(super) fn has_step(text: &str, step: &str) -> bool {
    step_names(text).iter().any(|n| n == step)
}

/// Steps in this order (a missing step is no order: false, never a panic).
pub(super) fn order(text: &str, steps: &[&str]) -> bool {
    steps.iter().all(|s| has_step(text, s)) && in_order(text, steps)
}

pub(super) fn has(text: &str, step: &str, phrases: &[&str]) -> bool {
    has_step(text, step) && {
        let body = step_body(text, step);
        phrases.iter().all(|p| body.contains(p))
    }
}

/// Moves the block of `step` directly behind the block of `after` (the layout is `  - name:` lines at level two).
pub(super) fn move_after(text: &str, step: &str, after: &str) -> String {
    let is_head = |l: &str| l.starts_with("  - ") && l.ends_with(':');
    let mut head = Vec::new();
    let mut blocks: Vec<(String, Vec<String>)> = Vec::new();
    for l in text.lines() {
        if is_head(l) {
            blocks.push((l.to_string(), vec![l.to_string()]));
        } else if let Some(b) = blocks.last_mut() {
            b.1.push(l.to_string());
        } else {
            head.push(l.to_string());
        }
    }
    let name = |s: &str| format!("  - {s}:");
    let i = blocks.iter().position(|b| b.0 == name(step)).unwrap();
    let moved = blocks.remove(i);
    let j = blocks.iter().position(|b| b.0 == name(after)).unwrap();
    blocks.insert(j + 1, moved);
    let mut out = head;
    out.extend(blocks.into_iter().flat_map(|b| b.1));
    out.join("\n") + "\n"
}

/// The main view: step after `fenster`, before `manifest`, with the rules of AUSSEHEN-SOFORT and AUSSEHEN-LEHREN.
pub(super) fn main_view(text: &str) -> bool {
    order(text, &["window", "main-view", "manifest"])
        && has(
            text,
            "main-view",
            &[
                "main-view-ai:0.0.18@fs",
                "src/preview.rs",
                "mode(capabilities)",
                "EXACTLY ONCE",
                "AUSSEHEN-LEHREN",
                "LEFT bar with symbols",
                "LARGE headings",
                "NO coloured badges",
                "empty state",
                "pictures-gate",
                "existing fs-components blocks",
            ],
        )
        && text.contains("call: main-view-ai:0.0.18@fs")
}

#[test]
fn main_view_step_comes_after_the_window() {
    let t = read("base-version");
    assert!(main_view(&t));
    assert!(!main_view(&t.replace("  - main-view:", "  - ansicht:")));
    assert!(!main_view(&move_after(&t, "main-view", "manifest")));
    assert!(!main_view(&t.replace("src/preview.rs", "src/model.rs")));
    assert!(!main_view(&t.replace("mode(capabilities)", "mode()")));
    assert!(!main_view(&t.replace("NO coloured badges", "badges")));
}

/// The picture pair gate: model | ours with the same state before the verdict; red goes to `bild-eskalation`.
pub(super) fn pair_gate(text: &str) -> bool {
    order(
        text,
        &[
            "picture",
            "guard",
            "picture-pair",
            "picture-pair-switch",
            "picture-ok",
        ],
    ) && has(
        text,
        "picture-pair",
        &[
            "SAME filter",
            "main-empty",
            "pictures-gate",
            "no tag without it",
        ],
    ) && has(
        text,
        "picture-pair-switch",
        &[
            "$context.picture_pair.red != false",
            "then: picture-escalation",
        ],
    ) && has(text, "picture-ok", &["paare: ${ $context.picture_pair }"])
        && has(text, "pre-tag", &["picture OK of the strategy (b7)"])
}

#[test]
fn picture_pair_gate_comes_before_the_verdict() {
    let t = read("base-version");
    assert!(pair_gate(&t));
    assert!(!pair_gate(
        &t.replace("  - picture-pair-switch:", "  - bildpaar-aus:")
    ));
    assert!(!pair_gate(&move_after(&t, "picture-pair", "picture-ok")));
    assert!(!pair_gate(&t.replace("SAME filter", "filter")));
    // the condition made constant false and the case sent on (the quote style of the `when` value does not matter)
    assert!(!pair_gate(
        &t.replace("$context.picture_pair.red != false", "false")
            .replace("then: picture-escalation", "then: continue")
    ));
    assert!(!pair_gate(
        &t.replace("paare: ${ $context.picture_pair }", "paare: x")
    ));
    assert!(!pair_gate(
        &t.replace("picture OK of the strategy (b7)", "picture OK")
    ));
}

/// The mandatory test `server-unresponsive`: in `binary-test`, in `gates`, in the lessons; a missing test is red.
pub(super) fn unresponsive(text: &str) -> bool {
    has(
        text,
        "binary-test",
        &[
            "`server-unresponsive`",
            "BOUNDED time",
            "a_hanging_instance_ends_the_start_with_an_error_in_bounded_time",
            "a missing test is RED",
        ],
    ) && has(text, "gates", &["`server-unresponsive`", "missing = red"])
        && has(
            text,
            "lessons-check",
            &["(12) the test `server-unresponsive`", "missing = red"],
        )
        && order(text, &["binary-test", "lessons-check", "gates"])
}

#[test]
fn test_server_unresponsive_is_mandatory_and_missing_is_red() {
    let t = read("base-version");
    assert!(unresponsive(&t));
    for (from, to) in [
        ("a missing test is RED", "a missing test is ok"),
        ("BOUNDED time", "some time"),
        ("(12) the test `server-unresponsive`", "(12) x"),
        (
            "the test `server-unresponsive` is one of the tests (missing = red)",
            "the tests",
        ),
    ] {
        assert!(!unresponsive(&t.replacen(from, to, 1)), "{from}");
    }
    assert!(t.contains("(g) MANDATORY test `server-unresponsive`"));
}

/// The bundle switch sits BEFORE `release`; not complete (or no answer) goes to `buendel-sammeln`, which ends.
pub(super) fn bundle(text: &str) -> bool {
    order(
        text,
        &[
            "pre-tag-switch",
            "bundle-question",
            "bundle-switch",
            "release",
        ],
    ) && has(
        text,
        "bundle-question",
        &[
            "Bundle complete? Otherwise keep collecting.",
            "functions",
            "fixes",
            "dependencies",
            "ONE release per program and day",
            "No answer is no yes",
        ],
    ) && has(
        text,
        "bundle-switch",
        &[
            "$context.bundle.blocker == true",
            "$context.bundle.complete == true",
            "then: bundle-collect",
        ],
    ) && has(
        text,
        "bundle-collect",
        &["then: end", "nothing is tagged", "collecting"],
    ) && has_step(text, "bundle-collect")
}

#[test]
fn bundle_question_comes_before_release() {
    let t = read("base-version");
    assert!(bundle(&t));
    assert!(!bundle(&move_after(&t, "bundle-question", "release")));
    assert!(!bundle(&move_after(&t, "bundle-switch", "release")));
    assert!(!bundle(&t.replace("  - bundle-question:", "  - frage:")));
    assert!(!bundle(
        &t.replace("then: bundle-collect", "then: continue")
    ));
    assert!(!bundle(&t.replace(
        "Bundle complete? Otherwise keep collecting.",
        "Complete?"
    )));
    assert!(!bundle(
        &t.replace("No answer is no yes", "No answer is yes")
    ));
    // a collecting step that does not end falls through into the next step
    let (head, tail) = t.split_once("  - bundle-collect:\n").unwrap();
    let open = format!(
        "{head}  - bundle-collect:\n{}",
        tail.replacen("then: end", "then: continue", 1)
    );
    assert!(!bundle(&open));
}

#[test]
fn head_rules_slot_look_bundle_are_kept() {
    let t = read("base-version");
    for p in [
        "(d) SLOT RULE (hint): WRITE code, tests, documentation and picture sketches without a build slot; BUILD only after the release of a slot",
        "(e) LOOK AT ONCE",
        "(f) BUNDLE ([BUENDEL-RELEASE]",
        "single release only for a blocker",
        "nearest EXISTING component",
        "may currently JUMP",
        "version = tag",
    ] {
        assert!(t.contains(p), "{p}");
        assert!(!t.replace(p, "x").contains(p), "{p}");
    }
    assert!(has(
        &t,
        "lessons-check",
        &["(13) the slot rule is kept", "(11) main view present"]
    ));
    assert!(has(&t, "feature-list", &["`reference`", "`main-view`"]));
}
