//! Pattern: none (test). `pin-cascade` (specification): ONE cascade after a new fs-types tag, Glied by Glied in DAG order. Per Glied: the existing `lift`,
//! strict lock check, gates (`CARGO_BUILD_JOBS=4`, `BUILD_PRIORITY=0`), branch CI, Opus review, `ff-and-tag` as the only way to main and tag, THEN the next Glied.
//! A red Glied aborts (no skipping, no repeat), resume with `ab`; the end checks one fs-types version in every lock. Counter-tests on changed copies.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::cascade::{cases, graph_ok, switches_ok, with_then, SWITCHES};
use support::cascade_rules::lock_rules_ok;
use support::workflows::{in_order, read, step_body};

/// The checks of workflow-pflege-2: neighbour pins, the hard pin-refs call and the three rules.
fn ok_neu(t: &str) -> bool {
    step_body(t, "neighbour-pins").contains("[DEV-DEPS-ZUERST]")
        && step_body(t, "neighbour-pins-next").contains("then: escalation")
        && !step_body(t, "neighbour-pins-next").contains("then: pin-lift")
        && step_body(t, "windows-caller").contains("[PIN-REFS-DIR]")
        && step_body(t, "windows-caller").contains("[PIN-INNEN-BIS-RELEASE]")
        && step_body(t, "windows-caller").contains("pin-refs.sh --dir")
        && [
            "[DEV-DEPS-ZUERST]",
            "[PIN-REFS-DIR]",
            "[PIN-INNEN-BIS-RELEASE]",
        ]
        .iter()
        .all(|r| t.contains(r))
}

fn ok(t: &str) -> bool {
    let to = |s: &str, target: &str| {
        let b = step_body(t, s);
        b.contains(&format!("then: {target}"))
    };
    in_order(
        t,
        &[
            "existing-check",
            "card",
            "state",
            "plan",
            "link-switch",
            "link-start",
            "rev-pins",
            "rev-pins-next",
            "neighbour-pins",
            "neighbour-pins-next",
            "pin-lift",
            "one-version-per-crate",
            "one-version-per-crate-next",
            "special",
            "windows-caller",
            "windows-next",
            "lock-strict",
            "gates",
            "gates-next",
            "push-branch",
            "branch-ci",
            "ci-next",
            "review",
            "review-next",
            "ff-tag",
            "ff-next",
            "next",
            "lock-end",
            "lock-end-next",
            "report",
            "escalation",
        ],
    ) && step_body(t, "pin-lift").contains("name: lift\n")
        && step_body(t, "ff-tag").contains("name: ff-and-tag\n")
        && !t.contains("name: release-flow")
        && !t.contains("tag-annotated")
        && step_body(t, "gates").contains("BUILD_PRIORITY=0")
        && step_body(t, "gates").contains("CARGO_BUILD_JOBS=4")
        && step_body(t, "gates").contains("[GATE-PIPEFAIL]")
        && t.contains("[KEINE-KALTEN-FLACHPROBEN-BIS-AUFRAEUMEN]")
        && step_body(t, "lock-strict").contains("strict = true")
        && step_body(t, "gates-next").contains("ABORT")
        && step_body(t, "gates-next").contains("then: escalation")
        && !step_body(t, "gates-next").contains("then: pin-lift")
        && to("next", "link-switch")
        && step_body(t, "review").contains("gate: opus-yes")
        && step_body(t, "escalation").contains("actor: human")
        && step_body(t, "escalation").contains("`ab`")
        && step_body(t, "lock-end").contains("SAME fs-types version")
        && step_body(t, "lock-end").contains("`fs-conformance`")
        && step_body(t, "rev-pins").contains("`rev` pins")
        && step_body(t, "rev-pins").contains("fs-people-directory")
        && step_body(t, "rev-pins").contains("fs-conformance")
        && step_body(t, "rev-pins-next").contains("then: escalation")
        && !step_body(t, "rev-pins-next").contains("then: pin-lift")
        && step_body(t, "one-version-per-crate").contains("DEV-DEPENDENCIES FIRST")
        && step_body(t, "one-version-per-crate").contains("cargo tree -d")
        && step_body(t, "one-version-per-crate").contains("exactly ONE state")
        && step_body(t, "one-version-per-crate").contains("cargo tree -d --workspace --target all")
        && ok_neu(t)
        && step_body(t, "one-version-per-crate-next").contains("then: escalation")
        && !step_body(t, "one-version-per-crate-next").contains("then: special")
        && step_body(t, "plan").contains("REAL dependencies")
        && graph_ok(t)
        && switches_ok(t)
        && step_body(t, "lock-strict").contains("FS_LOCK_ONLY_FROM=1")
        && step_body(t, "lock-strict").contains("FS_LOCK_STRICT=1")
        && step_body(t, "lock-end").contains("FS_LOCK_ONLY_FROM=1")
        && lock_rules_ok(t)
        && !t.contains("one source per fs crate")
        && step_body(t, "review").contains("delta: ")
        && step_body(t, "review").contains("tests: ")
        && step_body(t, "push-branch").contains("branch-prefix: ")
        && !t.contains("shared target")
        && [
            "[EIGENES-TARGET]",
            "[GATE-VOLLSTAENDIG-LAUFEN]",
            "[GATE-CI-UMGEBUNG]",
            "[GATE-FLACHER-KLON-OHNE-TAGS]",
            "[GATE-AUSGABE-NIE-KUERZEN]",
        ]
        .iter()
        .all(|r| step_body(t, "gates").contains(r))
        && step_body(t, "escalation").contains("ab: ${ if $context.lockende != null then null")
        && step_body(t, "link-switch").contains("plan.open_before")
        && step_body(t, "next").contains("plan.open_before")
        && step_body(t, "state").contains("erledigt")
        && t.contains(".input[\"trigger-tag\"]")
        && t.contains(".input.links")
        && t.contains(".input.ab")
}

#[test]
fn pin_cascade_follows_the_order_and_calls_the_existing_flows() {
    assert!(ok(&read("pin-cascade")));
}

#[test]
fn counter_own_tag_way_skipped_abort_or_changed_order_are_caught() {
    let t = read("pin-cascade");
    let bad = |x: String| x != t && !std::panic::catch_unwind(|| ok(&x)).unwrap_or(false);
    assert!(bad(t.replace("name: ff-and-tag\n", "name: release-flow\n")));
    assert!(bad(t.replace("name: lift\n", "name: lift-v2\n")));
    assert!(bad(t.replace("BUILD_PRIORITY=0", "BUILD_PRIORITY=5")));
    assert!(bad(t.replace("strict = true", "strict = false")));
    assert!(bad(t.replace("then: link-switch", "then: lock-end")));
    assert!(bad(t.replace("  - lock-strict:", "  - lock-x:")));
    assert!(bad(t.replacen("gate: opus-yes", "gate: none", 1)));
    assert!(bad(format!("{t}\n# tag-annotated\n")));
    // graph: jscalendar dropped, fs-rpc before fs-objects, fs-tasks before fs-people, a changed edge, the rev-pin step skipped
    let order = "# GLIEDER-ORDER: fs-interfaces, fs-objects, fs-jscalendar, fs-rpc, fs-components, fs-people, fs-tasks, fs-calendars";
    assert!(t.contains(order));
    assert!(bad(t.replace(order, "# GLIEDER-ORDER: fs-interfaces, fs-objects, fs-rpc, fs-components, fs-people, fs-tasks, fs-calendars")));
    assert!(bad(t.replace(order, "# GLIEDER-ORDER: fs-interfaces, fs-rpc, fs-objects, fs-jscalendar, fs-components, fs-people, fs-tasks, fs-calendars")));
    assert!(bad(t.replace(order, "# GLIEDER-ORDER: fs-interfaces, fs-objects, fs-jscalendar, fs-rpc, fs-components, fs-tasks, fs-people, fs-calendars")));
    assert!(bad(t.replace(
        "# DAG: fs-tasks <- fs-interfaces, fs-objects, fs-components, fs-jscalendar, fs-people",
        "# DAG: fs-tasks <- fs-interfaces, fs-objects, fs-components, fs-jscalendar"
    )));
    assert!(bad(t.replace(
        "# DAG: fs-rpc <- fs-types, fs-interfaces, fs-objects, fs-conformance",
        "# DAG: fs-rpc <- fs-types, fs-interfaces, fs-objects"
    )));
    assert!(bad(t.replace("  - rev-pins-next:", "  - rev-x:")));
    assert!(bad(t.replace("  - rev-pins:", "  - rev-x:")));
    assert!(bad(t.replace("  - one-version-per-crate:", "  - ein-x:")));
    assert!(bad(
        t.replace("  - one-version-per-crate-next:", "  - ein-x:")
    ));
    assert!(bad(t.replace("  - neighbour-pins:", "  - nachbar-x:")));
    assert!(bad(t.replace("  - neighbour-pins-next:", "  - nachbar-x:")));
    assert!(bad(t.replace(
        "cargo tree -d --workspace --target all",
        "cargo tree -d"
    )));
    assert!(bad(t.replace("pin-refs.sh --dir", "pin-refs.sh")));
    assert!(bad(t.replace("[PIN-INNEN-BIS-RELEASE]", "[X]")));
    assert!(bad(
        t.replace("DEV-DEPENDENCIES FIRST", "DEV-DEPENDENCIES LATER")
    ));
    assert!(bad(t.replace("cargo tree -d", "cargo tree")));
    // A2: every case of every switch, one by one (M4 gates-weiter red -> continue, M5 round case, M7 ff-weiter `sonst`)
    for (step, want) in SWITCHES {
        for (case, then) in *want {
            let new = if *then == "escalation" {
                "next"
            } else {
                "escalation"
            };
            assert!(
                bad(with_then(&t, step, case, new)),
                "{step}/{case} -> {new} must be caught"
            );
        }
        let first = cases(&t, step).remove(0).0;
        let cut = t.replacen(
            &format!("        - {first}:\n"),
            "        - umbenannt:\n",
            1,
        );
        assert!(
            bad(cut),
            "{step}: first case renamed/removed must be caught"
        );
    }
    assert!(bad(t.replacen(">= 3", ">= 4", 1)));
    assert!(bad(t.replace(
        "lockcheck.red == false and",
        "lockcheck.red != true and"
    )));
    assert!(bad(t.replace("\"JA\"", "\"NEIN\"")));
    // A4-A8
    assert!(bad(t.replace("FS_LOCK_ONLY_FROM=1", "")));

    assert!(bad(t.replace(
        "          delta: '${ $context.branch.basis }..${ $context.branch.head }'\n",
        ""
    )));
    assert!(bad(t.replace("branch-prefix: ", "branch: ")));
    assert!(bad(t.replace(
        "OWN target of the worktree",
        "shared target of the worktree"
    )));
    assert!(bad(t.replace(
        "        ab: ${ if $context.lockende != null then null else",
        "        ab: ${ if false then null else"
    )));
    assert!(bad(t.replace("plan.open_before", "plan.x")));
}

#[test]
fn the_cascade_calls_each_other_flow_only_by_run_and_passes_the_inputs() {
    let t = read("pin-cascade");
    let ff = step_body(&t, "ff-tag");
    for k in ["repo", "branch", "head", "tag", "allow", "workdir"] {
        assert!(
            ff.contains(&format!("          {k}: ")),
            "ff-and-tag input {k}"
        );
    }
    let lift = step_body(&t, "pin-lift");
    for k in ["repo", "commit", "libs"] {
        assert!(lift.contains(&format!("          {k}: ")), "lift input {k}");
    }
}

/// The jq of a `when: '${ ... }'` line, evaluated on `ctx` (the `$context` of the run): the real answer, not the wording.
fn when_is(t: &str, case: &str, ctx: &str) -> bool {
    use std::io::Write;
    let step = "one-version-per-crate-next";
    let expr = cases(t, step)
        .into_iter()
        .find(|c| c.0 == case)
        .map(|c| c.1)
        .expect("case exists");
    let expr = expr
        .trim()
        .trim_start_matches('\'')
        .trim_end_matches('\'')
        .trim_start_matches("${")
        .trim_end_matches('}')
        .to_string();
    let mut child = std::process::Command::new("jq")
        .args(["-e", "--argjson", "context", ctx, &expr])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("jq is installed (it is on the runner and in the dev tools)");
    child.stdin.take().unwrap().write_all(b"null").unwrap();
    child.wait().unwrap().success()
}

#[test]
fn status_next_reaches_the_green_way_and_stops_on_red_or_no_result() {
    let t = read("pin-cascade");
    let green = r#"{"one_version":{"red":false,"findings":[]}}"#;
    let red = r#"{"one_version":{"red":true,"findings":[]}}"#;
    let found = r#"{"one_version":{"red":false,"findings":[{"crate":"fs-rpc"}]}}"#;
    let none = r"{}";
    // green: only `gruen` fires
    assert!(!when_is(&t, "red", green) && when_is(&t, "green", green));
    // red, or a finding: `rot`, never `gruen`
    assert!(when_is(&t, "red", red) && !when_is(&t, "green", red));
    assert!(when_is(&t, "red", found) && !when_is(&t, "green", found));
    // no result: neither fires, so `without-result` (-> eskalation) decides
    assert!(!when_is(&t, "red", none) && !when_is(&t, "green", none));
}
