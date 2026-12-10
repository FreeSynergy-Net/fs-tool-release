use super::*;

/// The lanes round `pipelines`: fs-tasks only with `timeout 15`, never change the order of cards, hang reported, remote by `ls-remote`, max 2 builds.
pub(super) fn lanes(text: &str) -> bool {
    order(
        text,
        &[
            "ids-read",
            "board-read",
            "stuck-switch",
            "remote-state",
            "cards-sync",
            "sync-switch",
            "slots-check",
            "slots-spread",
            "slots-switch",
            "message",
            "stuck-report",
            "escalation",
        ],
    ) && has(
        text,
        "board-read",
        &[
            "`timeout 15 fs-tasks list",
            "never without `timeout`",
            "never starts or restarts a server",
        ],
    ) && has(
        text,
        "stuck-switch",
        &["then: stuck-report", "a missing result is never green"],
    ) && has(
        text,
        "stuck-report",
        &["NO agent starts or restarts a server", "then: end"],
    ) && has(text, "remote-state", &["`git ls-remote`", "No `gh` call"])
        && has(
            text,
            "cards-sync",
            &[
                "ORDER of the cards is NEVER changed",
                "ONE card per run",
                "timeout 15 fs-tasks claim",
                "carries red and round",
            ],
        )
        && has(
            text,
            "slots-spread",
            &[
                "at most 2 builds",
                "SLOT RULE",
                "WRITES code",
                "night order",
            ],
        )
        && has(
            text,
            "message",
            &[
                "bundled",
                "per lane",
                "WORD FOR WORD",
                "file path",
                "`git ls-remote`",
            ],
        )
        && has(
            text,
            "sync-switch",
            &[
                "($context.cards.round // 0) >= 3",
                "then: escalation",
                "then: cards-sync",
            ],
        )
        && has(
            text,
            "slots-switch",
            &[
                "($context.verteilung.round // 0) >= 3",
                "then: escalation",
                "then: slots-check",
            ],
        )
        && has(text, "escalation", &["then: end"])
        && has(text, "message", &["then: end"])
}

#[test]
fn lanes_round_is_led_in_fs_tasks_with_counted_loops() {
    let t = read("pipelines");
    assert!(lanes(&t));
    for (from, to) in [
        ("`timeout 15 fs-tasks list", "`fs-tasks list"),
        ("ORDER of the cards is NEVER changed", "order may change"),
        (
            "NO agent starts or restarts a server",
            "the agent restarts the server",
        ),
        ("`git ls-remote`", "memory"),
        ("($context.cards.round // 0) >= 3", "false"),
        ("($context.verteilung.round // 0) >= 3", "false"),
        ("WORD FOR WORD", "roughly"),
        ("at most 2 builds at the same time (`maximum`)", "builds"),
    ] {
        assert!(!lanes(&t.replace(from, to)), "{from}");
    }
    assert!(!lanes(&t.replace("  - slots-spread:", "  - verteilen:")));
    assert!(!lanes(&move_after(&t, "remote-state", "message")));
    // the escalation must end, else it falls out of the file
    let (head, tail) = t.split_once("  - escalation:\n").unwrap();
    assert!(!lanes(&format!(
        "{head}  - escalation:\n{}",
        tail.replacen("then: end", "then: continue", 1)
    )));
}

#[test]
fn lanes_round_files_and_mutants_are_red_in_the_schema_check() {
    assert!(read("pipelines").contains("name: pipelines"));
    // a `then` that names no step is red in the schema check
    assert_red("pipelines", "no step of this flow", |t| {
        t.replacen("then: stuck-report", "then: nirgends", 1)
    });
    assert_red("grundfassung", "no step of this flow", |t| {
        t.replacen("then: bundle-collect", "then: nirgends", 1)
    });
    assert_red("grundfassung", "no step of this flow", |t| {
        t.replacen(
            "$context.picture_pair.red != false }\n            then: picture-escalation",
            "$context.picture_pair.red != false }\n            then: nirgends",
            1,
        )
    });
}

#[test]
fn chain_rebase_hint_names_the_result_fields() {
    let t = read("katalog");
    let hint = |t: &str| {
        has(
            t,
            "chain-rebase",
            &[
                "HINT for the later script `chain-rebase`",
                "`aktuell`",
                "`rest`",
                "`erster`",
                "{ chain: . }",
            ],
        )
    };
    assert!(hint(&t));
    assert!(!hint(&t.replace("`rest`", "`x`")));
    assert!(!hint(
        &t.replace("HINT for the later script `chain-rebase`", "note")
    ));
}

#[test]
fn opus_conditions_hang_pretag_and_order() {
    let b = read("pipelines");
    let hang = |t: &str| has(t, "stuck-switch", &["$context.board.stuck != false"]);
    assert!(hang(&b));
    assert!(!hang(&b.replace(
        "$context.board.stuck != false",
        "$context.board.stuck == true"
    )));
    let g = read("grundfassung");
    let pre = |t: &str| {
        has(
            t,
            "pre-tag",
            &[
                "verdict: ${ $context.verdict }",
                "picture_pair: ${ $context.picture_pair }",
                "verdict.accepted != true",
                "picture_pair.red != false",
            ],
        )
    };
    assert!(pre(&g));
    assert!(!pre(
        &g.replace("verdict: ${ $context.verdict }", "verdict: x")
    ));
    assert!(!pre(&g.replace(
        "picture_pair: ${ $context.picture_pair }",
        "picture_pair: x"
    )));
    assert!(!pre(&g.replace("verdict.accepted != true", "x")));
    let ord = |t: &str| {
        has(
            t,
            "slots-spread",
            &[
                "order: ${ .input.order }",
                "1. finished states (ff / tag), 2. Opus reviews, 3. gates",
            ],
        ) && t.contains("order (ordered lane list")
    };
    assert!(ord(&b));
    assert!(!ord(&b.replace("order: ${ .input.order }", "x")));
    assert!(!ord(&b.replace("2. Opus reviews", "2. x")));
    let one = |t: &str| {
        t.matches("reference: ${ .input.reference }").count() == 1
            && has(
                t,
                "research",
                &[
                    "reference: ${ .input.reference }",
                    "never pick one yourself",
                ],
            )
            && has(
                t,
                "feature-list",
                &["`features.reference` is the model of `.input.reference`"],
            )
            && has(
                t,
                "picture-ok",
                &["model: ${ $context.features.reference }"],
            )
            && has(
                t,
                "main-view",
                &["reference: ${ $context.features.reference }"],
            )
            && has(
                t,
                "picture-pair",
                &["reference: ${ $context.features.reference }"],
            )
    };
    assert!(one(&g));
    assert!(!one(&g.replace(
        "model: ${ $context.features.reference }",
        "model: ${ .input.reference }"
    )));
    assert!(!one(&g.replacen(
        "        reference: ${ .input.reference }\n        dossier:",
        "        dossier:",
        1
    )));
    assert!(b.contains("lane 3 (people), lane 1 (components), lane 4, lane 5, lane 2"));
    assert!(has(&g, "picture-pair", &["ONE source"]));
}
