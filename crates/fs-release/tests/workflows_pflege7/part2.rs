use super::*;

#[test]
fn counter_a_bare_force_in_any_workflow_is_caught() {
    for f in FILES {
        let text = read(f);
        let bad = format!("{text}\n# git push --force origin main\n");
        assert!(!bare_force_hits(&bad).is_empty(), "{f}");
    }
    // the allowed forms stay allowed
    assert_eq!(
        bare_force_hits("`--force-with-lease=b:sha`, `--force` alone is refused, never --force"),
        [] as [std::string::String; 0]
    );
    let ff = read("ff-and-tag");
    let mutant = ff.replacen("WITHOUT force", "git push --force", 1);
    assert_ne!(bare_force_hits(&mutant), [] as [std::string::String; 0]);
}

pub(super) const KAT_ORDER: [&str; 18] = [
    "counter-start",
    "old-head",
    "chain-switch",
    "entry",
    "asset-check",
    "gen-catalog",
    "fresh-check",
    "check-next",
    "ff-via-strategy",
    "sign-await",
    "catalog-evidence",
    "raw-cache",
    "chain-next",
    "chains-next",
    "chain-rebase",
    "gen-count",
    "sign-count",
    "sign-new",
];

/// Asset check (not for a removal), the three generator checks, the fresh review, the ff by a person, the signed proof; the raw cache rule;
/// `catalog-bump` stays the event path and is not called.
pub(super) fn catalog_flow(text: &str) -> bool {
    in_order(text, &KAT_ORDER)
        && step_body(text, "asset-check").contains("if: ${ .input.mode != \"entfernen\" }")
        && step_body(text, "asset-check").contains("NEVER a draft")
        && [
            "`data` and `module`",
            "rpm -qpl",
            "programs/<name>/",
            "modules/<name>/service",
            "tar -tzf",
        ]
        .iter()
        .all(|p| step_body(text, "asset-check").contains(p))
        && ["gen_catalog.py --check", "unittest", "py_compile"]
            .iter()
            .all(|p| step_body(text, "gen-catalog").contains(p))
        && step_body(text, "fresh-check").contains("name: review")
        && step_body(text, "ff-via-strategy").contains("actor: human")
        && step_body(text, "sign-await").contains("packages.toml")
        && step_body(text, "raw-cache").contains("does not match the given sha256")
        && step_body(text, "raw-cache").contains("5 minutes")
        && step_body(text, "chain-rebase").contains("BOTH `## Unreleased")
        && !text.contains("name: catalog-bump")
        && catalog_loops_and_head(text)
}

/// Every step works on `kette.aktuell` (only `ketten-plan` reads the head of the order), the review gets the NEW head, a NEIN never goes on,
/// the two loops are counted and end in the escalation which is in the output.
pub(super) fn catalog_loops_and_head(text: &str) -> bool {
    let others = text.replace(&step_body(text, "chains-plan"), "");
    let review = step_body(text, "fresh-check");
    let next = step_body(text, "check-next");
    let gen = step_body(text, "gen-red");
    let cache = step_body(text, "raw-cache");
    let out = text.split("\noutput:\n").nth(1).unwrap_or("");
    !others.contains("${ .input.head }")
        && !others.contains("${ .input.program }")
        && !others.contains("${ .input.tag }")
        && !others.contains("${ .input.branch }")
        && review.contains("head: ${ $context.chain.aktuell.head }")
        && review.contains("branch: ${ $context.chain.aktuell.branch }")
        && step_body(text, "chain-rebase").contains("{ chain: . }")
        && next.contains("then: entry")
        && next.contains("then: escalation")
        && !next.contains("chain-next")
        && !next.contains("ff-via-strategy")
        && gen.contains("$context.counter.gen >= 3")
        && gen.contains("then: gen-count")
        && gen.contains("then: escalation")
        && step_body(text, "gen-count").contains("$context.counter.gen + 1")
        && step_body(text, "gen-count").contains("then: entry")
        && cache.contains("$context.counter.sign >= 1")
        && cache.contains("then: sign-count")
        && cache.contains("then: escalation")
        && step_body(text, "sign-count").contains("$context.counter.sign + 1")
        && step_body(text, "chains-next").contains("then: counter-start")
        && step_body(text, "old-head").contains("$context.chain.aktuell.branch")
        && step_body(text, "escalation").contains("eskaliert: true")
        && step_body(text, "escalation").contains("status: escalated")
        && out.contains("eskaliert:")
}

#[test]
fn catalog_checks_before_the_ff_and_proves_after_the_signing() {
    assert!(catalog_flow(&read("catalog")));
    assert!(step_names(&read("catalog-bump")).contains(&"bump".to_string()));
}

#[test]
fn counter_catalog_rule_breaks_are_caught() {
    let text = read("catalog");
    assert!(!catalog_flow(&swapped(
        &text,
        "gen-catalog",
        "ff-via-strategy"
    )));
    assert!(!catalog_flow(&swapped(
        &text,
        "catalog-evidence",
        "sign-await"
    )));
    for phrase in [
        "NEVER a draft",
        "py_compile",
        "rpm -qpl",
        "programs/<name>/",
        "does not match the given sha256",
        "5 minutes",
        "BOTH `## Unreleased",
        "packages.toml or scripts",
        "head: ${ $context.chain.aktuell.head }",
        "$context.counter.gen >= 3",
        "$context.counter.sign >= 1",
        "$context.counter.gen + 1",
        "then: gen-count",
        "then: sign-count",
        "eskaliert: true",
        "{ chain: . }",
    ] {
        assert!(!catalog_flow(&text.replace(phrase, "x")), "{phrase}");
    }
    // the review on the head of the order instead of the new head after the rebase; no head at all
    let review = step_body(&text, "fresh-check");
    let order_head = review.replace("$context.chain.aktuell.head", ".input.head");
    assert!(
        !catalog_flow(&text.replace(&review, &order_head)),
        "order head"
    );
    let none = review.replace("          head: ${ $context.chain.aktuell.head }\n", "");
    assert!(!catalog_flow(&text.replace(&review, &none)), "no head");
    // a NEIN that goes on to the ff
    let next = step_body(&text, "check-next");
    let nein = next.replace("then: entry", "then: ff-via-strategy");
    assert!(!catalog_flow(&text.replace(&next, &nein)), "NEIN goes on");
    let calls = text.replacen(
        "  - entry:",
        "  - x:\n      run:\n        workflow:\n          name: catalog-bump\n  - entry:",
        1,
    );
    assert!(!catalog_flow(&calls));
}

#[test]
fn release_flow_compares_versions_before_the_review_and_review_reads_the_ci() {
    let flow = read("release-flow");
    assert!(in_order(
        &flow,
        &[
            "lock-check",
            "version-sync",
            "address-check",
            "review-request"
        ]
    ));
    assert!(in_order(
        &flow,
        &["pins-and-release-commit", "gates", "lock-check"]
    ));
    let body = step_body(&flow, "version-sync");
    for p in [
        "Cargo.toml",
        "Cargo.lock",
        "CHANGELOG.md",
        "NEWEST chain",
        "v0.0.10",
    ] {
        assert!(body.contains(p), "{p}");
    }
    let review = read("review");
    assert!(in_order(
        &review,
        &["request", "ci-read", "read", "verdict", "bind"]
    ));
    assert!(step_body(&review, "ci-read").contains("ALL workflows"));
    assert!(review_delta(&review));
    assert!(review_own_folder(&review));
}

/// The delta mode is described in the header AND in the step `verdict`, the CI step reads all workflows.
pub(super) fn review_delta(review: &str) -> bool {
    review.contains("mode DELTA")
        && step_body(review, "verdict").contains("Delta mode - the report names")
}

/// Decision b7: scripts and logs only in the own TMPDIR, never in the shared scratchpad - in the header and in the steps `ci-lesen` and `read`.
pub(super) fn review_own_folder(review: &str) -> bool {
    let head = review.split("\ndocument:").next().unwrap_or("");
    let sentence = "only in the own TMPDIR under a unique name, never in the shared scratchpad";
    head.contains("[EIGENES-SKRIPT-EIGENER-ORDNER]")
        && head.contains(sentence)
        && ["ci-read", "read"].iter().all(|s| {
            step_body(review, s).contains("[EIGENES-SKRIPT-EIGENER-ORDNER]")
                && step_body(review, s).contains(sentence)
        })
}

#[test]
fn counter_a_late_version_check_or_a_missing_ci_step_is_caught() {
    let flow = read("release-flow");
    let late = swapped(&flow, "version-sync", "review-request");
    assert!(!in_order(
        &late,
        &["lock-check", "version-sync", "review-request"]
    ));
    let review = read("review");
    assert!(!in_order(
        &swapped(&review, "ci-read", "read"),
        &["ci-read", "read"]
    ));
    assert!(!review_delta(&review.replace("mode DELTA", "mode X")));
    assert!(!review_delta(
        &review.replace("Delta mode - the report names", "The report names")
    ));
    assert!(!review_own_folder(
        &review.replace("[EIGENES-SKRIPT-EIGENER-ORDNER]", "[X]")
    ));
    assert!(!review_own_folder(
        &review.replace("never in the shared scratchpad", "anywhere")
    ));
}

/// The expected runs per repo are listed BEFORE the tag and every one must exist and be green for the head; a missing run is red.
pub(super) fn ff_expected_runs(text: &str) -> bool {
    if !text.contains("  - expected-runs:\n") || !text.contains("  - runs-next:\n") {
        return false;
    }
    let list = step_body(text, "expected-runs");
    let next = step_body(text, "runs-next");
    let green = next.split("- green:").nth(1).unwrap_or("");
    let unknown = next.split("- unbekannt:").nth(1).unwrap_or("");
    in_order(text, &["expected-runs", "runs-next", "tag"])
        && list.contains("gh run list --commit <head>")
        && list.contains("NOT by an agent")
        && list.contains("EVERY run expected")
        && list.contains("a missing run is RED")
        && list.contains("release.yml")
        && list.contains("`msrv`")
        && list.contains("typing-test")
        && list.contains("head: ${ .input.head }")
        && list.contains("{ runs: . }")
        && next.contains("fehlend")
        && next.contains("then: escalation")
        && green.contains("when: '${ $context.runs.status == \"green\" }'")
        && unknown.contains("then: escalation")
        && next.rfind("- unbekannt:") > next.rfind("- green:")
}

#[test]
fn ff_and_tag_checks_every_expected_run_before_the_tag() {
    assert!(ff_expected_runs(&read("ff-and-tag")));
}
