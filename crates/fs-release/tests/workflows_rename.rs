//! Pattern: none (test). The flow `rename` (dry run without AI, approval before the GitHub rename, name lock): order, human steps, approval bound to the
//! checked head and to the pair old -> new. Each rule has a counter-test on a changed copy.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{in_order, read, step_body};

fn rename_is_sound(text: &str) -> bool {
    let order = [
        "dry-run",
        "plan-red",
        "plan-gate",
        "rebuild",
        "lock-set",
        "docs-follow",
        "afterwards",
        "gates",
        "head",
        "review",
        "review-again",
        "approval",
        "merge",
        "github-rename",
        "docs-publish",
        "forwarding",
        "release",
    ];
    let github = step_body(text, "github-rename");
    in_order(text, &order)
        && step_body(text, "dry-run").contains("actor: machine")
        && step_body(text, "dry-run").contains("scripts/rename dry-run")
        && step_body(text, "afterwards").contains("scripts/rename after")
        && step_body(text, "lock-set").contains("retired-names.txt")
        && step_body(text, "docs-follow").contains("name: docs-follow")
        && step_body(text, "approval").contains("gate: strategy-ok")
        && step_body(text, "approval").contains("net.freesynergy.approval")
        && github.contains("actor: human")
        && github.contains("gate: strategy-ok")
        && step_body(text, "review").contains("gate: opus-yes")
        && step_body(text, "after-again").contains("then: escalation")
        // B4: the approvals are bound to the checked head and to the pair old -> new
        && step_body(text, "head").contains("resolve-head")
        && step_body(text, "review").contains("head: ${ $context.head_resolved.head }")
        && !text.contains(".input.head")
        && step_body(text, "approval").contains("subject: ${ $context.head_resolved.head }")
        && step_body(text, "plan-gate").contains("subject: ${ .input.old + \"->\" + .input.new }")
        // B5: the red rounds of `after` are counted by the script
        && step_body(text, "after-again").contains(">= 3")
        // B6: a NO of the review goes back, from the third NO the person decides
        && step_body(text, "review-again").contains("then: rebuild")
        && step_body(text, "review-again").contains("then: escalation")
        && step_body(text, "review-again").contains(">= 3")
        && step_body(text, "plan-red").contains("$context.plan.red != false")
        && step_body(text, "merge").contains("actor: human")
        && step_body(text, "release").contains("old: ${ [.input.old] }")
}

#[test]
fn rename_runs_the_dry_run_first_and_renames_only_after_the_approval() {
    assert!(rename_is_sound(&read("rename")));
}

#[test]
fn counter_a_rename_without_the_gate_or_by_an_agent_is_caught() {
    let t = read("rename");
    assert!(!rename_is_sound(&t.replacen(
        "gate: strategy-ok",
        "gate: none",
        2
    )));
    let github = step_body(&t, "github-rename");
    let by_ai = github.replace("actor: human", "actor: ai");
    assert!(!rename_is_sound(&t.replacen(&github, &by_ai, 1)));
    assert!(!rename_is_sound(
        &t.replace("scripts/rename dry-run", "an agent looks")
    ));
    assert!(!rename_is_sound(&t.replace("retired-names.txt", "nothing")));
    let swapped = t
        .replacen("  - approval:", "  - zz:", 1)
        .replacen("  - github-rename:", "  - approval:", 1)
        .replacen("  - zz:", "  - github-rename:", 1);
    assert!(!rename_is_sound(&swapped));
}

#[test]
fn counter_a_rename_approval_of_another_head_or_a_stale_head_or_a_missing_no_is_caught() {
    let t = read("rename");
    assert!(rename_is_sound(&t));
    // B4: the approval without the subject filter, the review on a stale input head
    assert!(!rename_is_sound(
        &t.replace("subject: ${ $context.head_resolved.head }", "")
    ));
    assert!(!rename_is_sound(
        &t.replace("subject: ${ .input.old + \"->\" + .input.new }", "")
    ));
    assert!(!rename_is_sound(&t.replace(
        "head: ${ $context.head_resolved.head }",
        "head: ${ .input.head }"
    )));
    // B6: a NO that does not go back, a NO without the escalation
    assert!(!rename_is_sound(&t.replace(
        "then: rebuild\n        - yes:",
        "then: continue\n        - yes:"
    )));
    assert!(!rename_is_sound(&t.replacen(
        ">= 3 }'\n            then: escalation\n        - nein:",
        ">= 3 }'\n            then: continue\n        - nein:",
        1
    )));
    // plan-red: a run without result (rc 2) must not pass
    assert!(!rename_is_sound(
        &t.replace("$context.plan.red != false", "$context.plan.red")
    ));
    // order: the merge after the rename is caught
    let swapped = t
        .replacen("  - merge:", "  - zz:", 1)
        .replacen("  - github-rename:", "  - merge:", 1)
        .replacen("  - zz:", "  - github-rename:", 1);
    assert!(!rename_is_sound(&swapped));
}

/// Lessons L1, L2, L5 of the first rename (review-umbau-activity): the lock check after the write mode, the keep list
/// in the dry run and the after-check, the docs only after the rename. Each rule has a counter-test.
fn lessons_are_wired(text: &str) -> bool {
    in_order(text, &["rebuild", "lock", "lock-next", "lock-set"])
        && step_body(text, "lock").contains("cargo metadata --locked")
        && step_body(text, "lock-next").contains("then: rebuild")
        && step_body(text, "lock-next").contains("then: continue")
        && step_body(text, "dry-run").contains("keep: ${ .input.keep }")
        && step_body(text, "afterwards").contains("keep: ${ .input.keep }")
        && in_order(text, &["github-rename", "docs-publish"])
        && step_body(text, "docs-publish").contains("NACH der GitHub-Umbenennung")
        // strategy order: code merge, GitHub rename, docs merge, remotes, catalog (own last step), then the release
        && in_order(
            text,
            &["merge", "github-rename", "docs-publish", "remotes", "pins", "forwarding", "catalog-update", "release"],
        )
        && step_body(text, "pins").contains("rename --pins")
        && step_body(text, "pins").contains("AFTER the GitHub rename")
        && step_body(text, "rebuild").contains("leaves pin URLs")
        && step_body(text, "catalog-update").contains("fs-catalog")
        && step_body(text, "catalog-update").contains("replaces")
        && !step_body(text, "merge").contains("of fs-catalog")
        // the name lock is written before `after`, in effect at the end
        && in_order(text, &["lock-set", "afterwards"])
        && step_body(text, "lock-set").contains("geschrieben vor nachher, wirksam am Schluss")
        // lock loop: round counter and escalation like the other flows
        && step_body(text, "lock").contains("`round`")
        && step_body(text, "lock-next").contains("lock.round")
        && step_body(text, "lock-next").contains(">= 3")
        && step_body(text, "lock-next").contains("then: escalation")
        // keep example is valid JSON (double quotes, escaped in the YAML string), not single quotes
        && step_body(text, "dry-run").contains("[{\\\"pattern\\\": \\\"history.*\\\", \\\"reason\\\"")
        && !step_body(text, "dry-run").contains("{'pattern'")
        // parts of the script that do not exist yet are marked as specification
        && step_body(text, "lock").contains("(Spezifikation, Skript folgt")
        && step_body(text, "rebuild").contains("(Spezifikation, Skript folgt")
}

#[test]
fn rename_lessons_l1_l2_l5_are_wired() {
    assert!(lessons_are_wired(&read("rename")));
}

#[test]
fn counter_a_lock_check_that_does_not_go_back_or_a_docs_step_before_the_rename_is_caught() {
    let t = read("rename");
    assert!(!lessons_are_wired(&t.replace(
        "then: rebuild\n        - green",
        "then: continue\n        - gruen"
    )));
    assert!(!lessons_are_wired(
        &t.replace("cargo metadata --locked", "cargo check")
    ));
    assert!(!lessons_are_wired(&t.replace(
        "NACH der GitHub-Umbenennung",
        "vor der GitHub-Umbenennung"
    )));
    assert!(!lessons_are_wired(&t.replace("keep: ${ .input.keep }", "")));
    let swapped = t
        .replacen("  - docs-publish:", "  - zz:", 1)
        .replacen("  - github-rename:", "  - docs-publish:", 1)
        .replacen("  - zz:", "  - github-rename:", 1);
    assert!(!lessons_are_wired(&swapped));
}

#[test]
fn counter_order_rounds_json_and_spec_marks_of_the_corrected_lessons_are_caught() {
    let t = read("rename");
    // the catalog before the GitHub rename (back in `merge`), the catalog step missing, the catalog before the remotes
    assert!(!lessons_are_wired(
        &t.replace("the own last step `catalog-update`)", "of fs-catalog)")
            .replace("(NOT fs-catalog, that is", "(of fs-catalog, that is")
    ));
    let swapped = t
        .replacen("  - catalog-update:", "  - zz:", 1)
        .replacen("  - remotes:", "  - catalog-update:", 1)
        .replacen("  - zz:", "  - remotes:", 1);
    assert!(!lessons_are_wired(&swapped));
    // the lock loop without the round counter or the escalation
    assert!(!lessons_are_wired(&t.replace("lock.round", "lock.x")));
    let no_esc = step_body(&t, "lock-next").replace("then: escalation", "then: rebuild");
    assert!(!lessons_are_wired(&t.replacen(
        &step_body(&t, "lock-next"),
        &no_esc,
        1
    )));
    // the keep example with single quotes (no valid JSON), the lock step without the spec mark, the name lock text
    assert!(!lessons_are_wired(
        &t.replace("\\\"pattern\\\"", "'pattern'")
    ));
    assert!(!lessons_are_wired(&t.replace(
        "(Spezifikation, Skript folgt - the script step",
        "(the script step"
    )));
    assert!(!lessons_are_wired(
        &t.replace("wirksam am Schluss", "sofort")
    ));
}

fn chain_is_sound(text: &str) -> bool {
    let order = [
        "mode",
        "dry-run",
        "release",
        "escalation",
        "chain-clone",
        "chain-plan",
        "chain-plan-red",
        "chain-write",
        "chain-lock",
        "chain-lock-next",
        "chain-check",
        "chain-check-next",
        "chain-pointers",
        "chain-semver",
        "chain-semver-next",
        "chain-report",
    ];
    in_order(text, &order)
        && step_body(text, "mode").contains("then: chain-clone")
        && step_body(text, "mode").contains("then: continue")
        // the old flow ends at its release and never falls into the chain
        && step_body(text, "release").contains("then: end")
        // no step of the chain is a human or an AI step: it works in scratch clones and pushes nothing
        && ["chain-clone", "chain-plan", "chain-write", "chain-lock", "chain-check", "chain-pointers", "chain-report"]
            .iter()
            .all(|s| step_body(text, s).contains("actor: machine"))
        // the lock and the check run as scripts of this repo, in the scratch clones
        && step_body(text, "chain-lock").contains("call: rename-chain-lock:")
        && step_body(text, "chain-check").contains("call: rename-chain-check:")
        // a pointer that breaks its users ends the chain: the semver check is never skipped on this path
        && step_body(text, "chain-semver").contains("semver: true")
        && step_body(text, "chain-semver-next").contains("$context.semver.red != false")
        && step_body(text, "chain-plan-red").contains("$context.plan.red != false")
        && step_body(text, "chain-lock-next").contains("then: end")
        && step_body(text, "chain-report").contains("then: end")
        && step_body(text, "chain-write").contains("No push, no tag")
}

#[test]
fn rename_has_a_stage_2_chain_that_works_in_scratch_clones_and_leaves_the_old_flow_alone() {
    let t = read("rename");
    assert!(chain_is_sound(&t));
    assert!(rename_is_sound(&t));
}

#[test]
fn counter_a_chain_that_falls_through_or_is_not_a_machine_step_is_caught() {
    let t = read("rename");
    // the release no longer ends: the program flow would run into the chain
    let release = step_body(&t, "release");
    assert!(!chain_is_sound(&t.replacen(
        &release,
        &release.replace("then: end", "then: continue"),
        1
    )));
    // the red plan no longer stops the chain
    assert!(!chain_is_sound(&t.replace(
        "$context.plan.red != false }'\n            then: end\n        - green:\n            then: continue\n      metadata:\n        freesynergy.net:actor: machine\n        freesynergy.net:actor-type: Service\n        freesynergy.net:gate: none\n        freesynergy.net:kind: objective\n        freesynergy.net:summary: \"Control flow - a red or missing plan",
        "$context.plan.red == true }'\n            then: end\n        - green:\n            then: continue\n      metadata:\n        freesynergy.net:actor: machine\n        freesynergy.net:actor-type: Service\n        freesynergy.net:gate: none\n        freesynergy.net:kind: objective\n        freesynergy.net:summary: \"Control flow - a red or missing plan"
    )));
    // the write step by an agent
    let write = step_body(&t, "chain-write");
    assert!(!chain_is_sound(&t.replacen(
        &write,
        &write.replace("actor: machine", "actor: ai"),
        1
    )));
    // the lock step with another call, the semver step without the check
    assert!(!chain_is_sound(
        &t.replace("call: rename-chain-lock:", "call: chain-lock-own:")
    ));
    assert!(!chain_is_sound(&t.replace("        semver: true\n", "")));
}
