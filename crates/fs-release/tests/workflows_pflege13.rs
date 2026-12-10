//! Pattern: none (test). The pull request path of `upstream-anfrage` (same gates as an issue, attitude switch for Blinc, only the human sends) and
//! the cut of `entscheidung` (connected with `ask` and `record`), checked on the PARSED workflow (steps, switch cases, calls, `if`, `then`), not by text search.
//! The real file is green; every mutant (a change of the parsed tree) is red.

#[path = "workflows_pflege13/jumps.rs"]
mod jumps;
#[path = "workflows_pflege13/model.rs"]
mod model;
#[path = "workflows_pflege13/rules.rs"]
mod rules;

use model::*;
use rules::{cut_ok, pr_ok};
use serde_json::Value;

type Mut = (&'static str, fn(&mut Value));

#[test]
fn the_real_pull_request_path_is_green() {
    let d = load("upstream-anfrage");
    assert_eq!(pr_ok(&d), Ok(()));
}

#[test]
fn the_real_cut_is_connected_and_green() {
    assert_eq!(cut_ok(&load("entscheidung")), Ok(()));
}

const PR_MUTANTS: [Mut; 33] = [
    ("M1 no `if` at pr-hand-text", |d| {
        remove_key(d, "pr-hand-text", "if");
    }),
    ("M2 pr-weiche never red", |d| {
        set_when(d, "pr-switch", "pr-wartet", "${ false }");
    }),
    ("M3 no check of fundstellen", |d| {
        replace_in_when(d, "fundstellen // []", "[]");
    }),
    ("M4 no pr case in art-weiche", |d| {
        drop_case(d, "kind-switch", "pr");
    }),
    ("M5 pr-rot without `then: end`", |d| {
        remove_key(d, "pr-red", "then");
    }),
    ("M6 time limit 140", |d| {
        set_with(
            d,
            "pr-after-answer",
            "deadline_days",
            "${ .input.deadline_days // 140 }",
        );
    }),
    ("M7 pr-hand-text calls send-issue", |d| {
        set_text(d, "pr-hand-text", "call", "send-issue:0.0.18@fs");
    }),
    ("M8 no Blinc case", |d| {
        drop_case(d, "pr-stance-switch", "blinc");
    }),
    ("M9 Blinc condition false", |d| {
        set_when(d, "pr-stance-switch", "blinc", "${ false }");
    }),
    ("M10 no rules of the target", |d| {
        drop_step(d, "pr-target-rules");
    }),
    ("M11 no pr-ki-weiche", |d| drop_step(d, "pr-ai-switch")),
    ("M12 no duplicates", |d| drop_step(d, "pr-duplicates")),
    ("M13 duplicates do not stop", |d| {
        set_then(d, "pr-duplicates-switch", "doppelt", "continue");
    }),
    ("M14 no text gate", |d| drop_step(d, "pr-text-gate")),
    ("M15 text gate hits do not stop", |d| {
        set_then(d, "pr-text-switch", "treffer", "continue");
    }),
    ("M16 no copy block", |d| drop_step(d, "pr-copy-block")),
    ("M17 no preview gate", |d| {
        drop_step(d, "pr-preview-switch");
    }),
    ("M18 text gate moved behind the approval", |d| {
        move_step_to_end(d, "pr-text-gate");
    }),
    ("M19 AI note always on", |d| {
        set_with(d, "pr-text-gate", "ai_notice", "true");
    }),
    ("M20 Blinc keeps the note", |d| {
        edit(d, "pr-without-note", |s| s["set"]["ai"] = true.into());
    }),
    ("M21 approval by the machine", |d| {
        set_meta(d, "pr-approval", "actor", "machine");
    }),
    ("M22 approval without gate", |d| {
        set_meta(d, "pr-approval", "gate", "none");
    }),
    ("M23 approval of the raw text", |d| {
        set_with(d, "pr-approval", "block", "${ .input.pr_text }");
    }),
    ("M24 pr-hand-text by the machine", |d| {
        set_meta(d, "pr-hand-text", "actor", "machine");
    }),
    ("M25 pr-ki-hinweis another call", |d| {
        set_text(d, "pr-ai-notice", "call", "note-history:0.0.18@fs");
    }),
    ("M26 mit-vermerk falls into ohne-vermerk", |d| {
        remove_key(d, "pr-with-note", "then");
    }),
    ("X1 pr-ohne-vermerk jumps to pr-freigabe", |d| {
        set_text(d, "pr-without-note", "then", "pr-approval");
    }),
    ("X2 case andere jumps to pr-freigabe", |d| {
        set_then(d, "pr-stance-switch", "andere", "pr-approval");
    }),
    ("X5 pr-dubletten jumps to pr-freigabe", |d| {
        set_text(d, "pr-duplicates", "then", "pr-approval");
    }),
    ("X4 pr-weiche: first or becomes and", |d| {
        replace_in_when(d, " or ", " and ");
    }),
    ("X6 Blinc condition and false", |d| {
        set_when(
            d,
            "pr-stance-switch",
            "blinc",
            r#"${ .input.upstream == "blinc" and false }"#,
        );
    }),
    ("K1 no stop for ai == abgelehnt", |d| {
        drop_case(d, "pr-stance-switch", "target-lehnt-ai-ab");
    }),
    ("K2 ai == abgelehnt goes on", |d| {
        set_then(d, "pr-stance-switch", "target-lehnt-ai-ab", "continue");
    }),
];

fn replace_in_when(d: &mut Value, from: &str, to: &str) {
    let now = cases(d, "pr-switch")
        .into_iter()
        .find(|x| x.0 == "pr-wartet")
        .unwrap()
        .1;
    set_when(d, "pr-switch", "pr-wartet", &now.replace(from, to));
}

#[test]
fn every_pull_request_mutant_is_red() {
    let orig = load("upstream-anfrage");
    for (name, m) in PR_MUTANTS {
        let mut d = orig.clone();
        m(&mut d);
        assert_ne!(d, orig, "{name} changed nothing");
        let why = pr_ok(&d)
            .err()
            .unwrap_or_else(|| panic!("{name} stays GREEN"));
        println!("RED {name}: {why}");
    }
}

const CUT_MUTANTS: [Mut; 7] = [
    ("C1 ask without cut.open", |d| {
        set_text(d, "ask", "if", "${ $context.verdict.open }");
    }),
    ("C2 record without cut.open", |d| {
        set_text(d, "record", "if", "${ $context.verdict.open }");
    }),
    ("C3 ask only by cut", |d| {
        set_text(d, "ask", "if", "${ $context.cut.open }");
    }),
    ("X3 ask: or becomes and", |d| {
        set_text(
            d,
            "ask",
            "if",
            "${ $context.verdict.open and $context.cut.open }",
        );
    }),
    ("C4 cut without gate", |d| {
        set_meta(d, "cut", "gate", "none");
    }),
    ("C5 record gets no cut", |d| {
        remove_key_in_with(d, "record", "cut");
    }),
    ("C6 cut writes another field", |d| {
        edit(d, "cut", |s| {
            s["export"]["as"] = "${ $context + { x: . } }".into();
        });
    }),
];

fn remove_key_in_with(d: &mut Value, n: &str, k: &str) {
    edit(d, n, |s| {
        s["with"].as_object_mut().unwrap().remove(k);
    });
}

#[test]
fn every_cut_mutant_is_red() {
    let orig = load("entscheidung");
    for (name, m) in CUT_MUTANTS {
        let mut d = orig.clone();
        m(&mut d);
        assert_ne!(d, orig, "{name} changed nothing");
        let why = cut_ok(&d)
            .err()
            .unwrap_or_else(|| panic!("{name} stays GREEN"));
        println!("RED {name}: {why}");
    }
}

/// The counter-probe of the old tautology: a real change of the actor of `pr-freigabe` is red, the real file is not.
#[test]
fn the_counter_probe_of_the_human_gate_is_real() {
    let orig = load("upstream-anfrage");
    assert_eq!(meta(&orig, "pr-approval", "actor"), "human");
    let mut d = orig.clone();
    set_meta(&mut d, "pr-approval", "actor", "ai");
    assert!(pr_ok(&orig).is_ok() && pr_ok(&d).is_err());
}
