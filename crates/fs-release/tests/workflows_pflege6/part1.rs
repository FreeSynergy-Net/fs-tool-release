use super::*;

pub(super) const RULES_MD: &str = "/srv/FreeSynergy/.scratch/api-runner/rules.md";

pub(super) fn position(text: &str, step: &str) -> usize {
    step_names(text)
        .iter()
        .position(|n| n == step)
        .unwrap_or_else(|| panic!("no step {step}"))
}

/// Swaps the names of two steps (the bodies stay): the same flow with the two steps in the other order.
pub(super) fn swapped(text: &str, a: &str, b: &str) -> String {
    text.replacen(&format!("  - {a}:"), "  - zz-tmp:", 1)
        .replacen(&format!("  - {b}:"), &format!("  - {a}:"), 1)
        .replacen("  - zz-tmp:", &format!("  - {b}:"), 1)
}

/// The [EFFIZIENZ] rules as step rules: every phrase is in the file.
pub(super) fn has_rules(text: &str, phrases: &[&str]) -> bool {
    text.contains("[EFFIZIENZ]") && phrases.iter().all(|p| text.contains(p))
}

pub(super) const BUILD_RULES: [&str; 6] = [
    "one gate cycle",
    "once per head",
    "head hash",
    "files the order names",
    "script",
    "rc=124",
];
pub(super) const REVIEW_RULES: [&str; 6] = [
    "delta",
    "file list",
    "once per head",
    "head hash",
    "files the order names",
    "rc=124",
];

#[test]
fn agent_run_and_review_carry_the_efficiency_rules() {
    assert!(has_rules(&read("agent-run"), &BUILD_RULES));
    assert!(has_rules(&read("review"), &REVIEW_RULES));
}

#[test]
fn counter_a_missing_efficiency_rule_is_caught() {
    for phrase in BUILD_RULES {
        let text = read("agent-run").replace(phrase, "");
        assert!(!has_rules(&text, &BUILD_RULES), "{phrase}");
    }
    for phrase in REVIEW_RULES {
        let text = read("review").replace(phrase, "");
        assert!(!has_rules(&text, &REVIEW_RULES), "{phrase}");
    }
}

#[test]
fn the_place_of_rules_md_is_named_where_the_orders_are_explained() {
    for text in [
        read("agent-run"),
        read("review"),
        std::fs::read_to_string(support::workflows::root().join("workflows/README.md")).unwrap(),
        std::fs::read_to_string(support::workflows::root().join("docs/prompt-template.md"))
            .unwrap(),
    ] {
        assert!(text.contains(RULES_MD));
        assert!(!text.replace(RULES_MD, "").contains(RULES_MD));
    }
}

/// Look up first, evaluate, ask only on `open`, write down; the question step of `user-decision` also starts with the search.
pub(super) fn decision_flow(text: &str) -> bool {
    let ask = step_body(text, "ask");
    step_names(text)
        == [
            "adr-search",
            "evaluate",
            "research",
            "cut",
            "draft",
            "counter-check",
            "ask",
            "record",
        ]
        && step_body(text, "adr-search").contains("actor: machine")
        && step_body(text, "adr-search").contains("call: adr-search:")
        && step_body(text, "evaluate").contains("actor: ai")
        && ask.contains("actor: human")
        && ask.contains("gate: human")
        && ask.contains("name: user-decision")
        && ask
            .contains("if: ${ $context.verdict.open or $context.cut.open or $context.draft.open }")
        && step_body(text, "record").contains("actor: ai")
        && step_body(text, "draft").contains("actor: ai")
        && step_body(text, "draft").contains("gate: strategy-ok")
        && step_body(text, "draft").contains("ENTWURF-<name>.md")
        && ask.contains("$context.draft.open")
}

#[test]
fn entscheidung_searches_the_adrs_before_it_asks() {
    assert!(decision_flow(&read("entscheidung")));
    let first = &step_names(&read("user-decision"))[0];
    assert_eq!(first, "adr-search");
    assert!(step_body(&read("user-decision"), first).contains("actor: machine"));
}

#[test]
fn counter_asking_first_or_a_search_by_the_agent_is_caught() {
    let text = read("entscheidung");
    assert!(!decision_flow(&swapped(&text, "adr-search", "ask")));
    assert!(!decision_flow(&text.replacen(
        "actor: machine\n        freesynergy.net:actor-type: Service",
        "actor: ai\n        freesynergy.net:actor-type: Application",
        1
    )));
    assert!(!decision_flow(&text.replace(
        "if: ${ $context.verdict.open or $context.cut.open or $context.draft.open }",
        ""
    )));
    let decision = read("user-decision");
    assert_ne!(
        step_names(&swapped(&decision, "adr-search", "question"))[0],
        "adr-search"
    );
}

/// First the texts (ADR 0057, Words/MF2, de and en, gate `texts-check`), then the tokens; the check is a script.
pub(super) fn texts_before_tokens(text: &str) -> bool {
    let texte = step_body(text, "texts-step");
    ["texts-step", "texts-check", "texts-again"]
        .iter()
        .all(|s| position(text, s) < position(text, "count"))
        && texte.contains("actor: ai")
        && texte.contains("ADR 0057")
        && texte.contains("MF2")
        && texte.contains("German and English")
        && step_body(text, "texts-check").contains("actor: machine")
        && step_body(text, "texts-check").contains("call: texts-check:")
}

#[test]
fn frontend_umbau_converts_the_texts_before_the_tokens() {
    assert!(texts_before_tokens(&read("frontend-umbau")));
}

#[test]
fn counter_texts_after_tokens_or_without_the_gate_are_caught() {
    let text = read("frontend-umbau");
    assert!(!texts_before_tokens(&swapped(&text, "texts-step", "count")));
    assert!(!texts_before_tokens(&text.replace("MF2", "Fluent")));
    assert!(!texts_before_tokens(
        &text.replace("call: texts-check:", "call: other:")
    ));
}

#[test]
fn the_jumps_back_that_were_only_in_the_summary_are_switch_with_then() {
    for (f, step, target) in [
        ("frontend-round", "picture-again", "then: gap-list"),
        ("frontend-round", "gates-again", "then: build"),
        ("frontend-round", "menu-comparison-again", "then: build"),
        (
            "dossier",
            "building-block-assignment-again",
            "then: research",
        ),
        ("frontend-round", "acceptance-again", "then: build"),
        ("bugfix", "red-back", "then: fix"),
        ("frontend-umbau", "texts-again", "then: texts-step"),
    ] {
        let body = step_body(&read(f), step);
        assert!(
            body.contains("switch:") && body.contains(target),
            "{f} {step}"
        );
        assert!(body.contains("actor: machine"), "{f} {step}");
    }
}

#[test]
fn counter_a_jump_to_a_missing_step_is_red() {
    assert_red("bugfix", "no step of this flow", |t| {
        t.replacen("then: fix", "then: fx", 1)
    });
    assert_red("frontend-round", "no step of this flow", |t| {
        t.replacen("then: gap-list", "then: gap-lst", 1)
    });
}

/// The fixed order of a Frontend round as a rule: block analysis (dossier), look (stil-analyse and its check), composition (build).
pub(super) fn block_look_composition(text: &str) -> bool {
    position(text, "dossier") < position(text, "style-analysis")
        && position(text, "style-analysis") < position(text, "style-check")
        && position(text, "style-check") < position(text, "style-again")
        && position(text, "style-again") < position(text, "build")
}

#[test]
fn block_analysis_comes_before_the_look_before_the_composition() {
    let text = read("frontend-round");
    assert!(block_look_composition(&text));
    let dossier = read("dossier");
    assert!(position(&dossier, "research") < position(&dossier, "building-block-assignment"));
    assert!(position(&dossier, "building-block-assignment-again") < position(&dossier, "publish"));
    assert!(step_body(&dossier, "building-block-assignment").contains("kind: objective"));
}

#[test]
fn counter_composition_before_the_look_is_caught() {
    let text = read("frontend-round");
    // a rule recognises the swap (not only: the swap happened)
    assert!(!block_look_composition(&swapped(
        &text,
        "style-analysis",
        "build"
    )));
    assert!(!block_look_composition(&swapped(
        &text,
        "dossier",
        "style-analysis"
    )));
    assert!(!block_look_composition(&swapped(
        &text,
        "style-check",
        "style-again"
    )));
}

#[test]
fn the_style_analysis_has_a_script_check_that_jumps_back() {
    let text = read("frontend-round");
    let check = step_body(&text, "style-check");
    assert!(check.contains("actor: machine") && check.contains("kind: objective"));
    let again = step_body(&text, "style-again");
    assert!(
        again.contains("switch:")
            && again.contains("then: style-analysis")
            && again.contains("then: style-escalation")
    );
    // counter-test: a jump to a missing step is red
    assert_red("frontend-round", "no step of this flow", |t| {
        t.replacen("then: style-analysis", "then: style-analyze", 1)
    });
}

#[test]
fn bad_input_of_the_block_check_goes_to_the_person_not_back_to_research() {
    let text = read("dossier");
    let again = step_body(&text, "building-block-assignment-again");
    let first: Vec<&str> = again.lines().filter(|l| l.contains("then:")).collect();
    assert_eq!(first[0].trim(), "then: input-error");
    assert!(again.contains("$context.building_blocks.fehler") && again.contains("then: research"));
    let stop = step_body(&text, "input-error");
    assert!(stop.contains("actor: human") && stop.contains("then: end"));
    assert!(step_body(&text, "publish").contains("then: end"));
    assert!(step_body(&text, "building-block-assignment")
        .contains("${ .input.dossier }/building_blocks.md"));
}

/// The release of `frontend-round` is skipped by a `switch` step in front of it (case `release == false` goes to `end`), not by an `if` on the
/// release step: a skipped step falls into the next step (`stil-eskalation`) in Serverless Workflow 1.0.
pub(super) fn release_is_skipped_by_a_switch(text: &str) -> bool {
    let r = position(text, "release");
    let weiche = step_body(text, "release-switch");
    position(text, "release-switch") + 1 == r
        && weiche.contains("      switch:\n")
        && weiche.contains("when: '${ .input.release == false }'\n            then: end")
        && weiche.contains("then: continue")
        && !step_body(text, "release").contains("      if:")
        && step_body(text, "release").contains("      then: end\n")
}
