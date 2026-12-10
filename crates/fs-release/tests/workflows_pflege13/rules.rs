//! The rules the pull request path of `upstream-anfrage` and the cut of `entscheidung` must keep, checked on the parsed tree.
//! `Err` names the first rule that is broken.

use super::jumps::{exact_cut_ok, exact_ok, jumps_ok};
use super::model::*;
use serde_json::Value;

type R = Result<(), String>;

fn need(ok: bool, msg: &str) -> R {
    if ok {
        Ok(())
    } else {
        Err(msg.to_string())
    }
}

/// The PR path, in this order: after `pr-weiche` every gate of the issue path, then the human.
const CHAIN: [&str; 17] = [
    "kind-switch",
    "pr-after-answer",
    "pr-switch",
    "pr-target-rules",
    "pr-first-contact-read",
    "pr-ai-switch",
    "pr-ai-notice",
    "pr-stance-switch",
    "pr-with-note",
    "pr-without-note",
    "pr-duplicates",
    "pr-duplicates-switch",
    "pr-rules",
    "pr-text-gate",
    "pr-text-switch",
    "pr-copy-block",
    "pr-preview-switch",
];

/// A PR gate calls the SAME call as its issue step (reuse, no copy).
const SAME_CALL: [(&str, &str); 6] = [
    ("pr-target-rules", "target-rules-read"),
    ("pr-first-contact-read", "first-contact-read"),
    ("pr-ai-notice", "ai-notice"),
    ("pr-duplicates", "duplicates"),
    ("pr-rules", "rules"),
    ("pr-text-gate", "text-gate"),
];

fn chain(d: &Value) -> R {
    let mut last = None;
    for n in CHAIN
        .iter()
        .chain(["pr-approval", "pr-hand-text", "pr-red"].iter())
    {
        let p = pos(d, n).ok_or(format!("step {n} is missing"))?;
        need(
            last.is_none_or(|l| p > l),
            &format!("step {n} is out of order"),
        )?;
        last = Some(p);
    }
    need(
        pos(d, "pr-copy-block").is_some_and(|k| k < pos(d, "pr-approval").unwrap()),
        "copy block after the approval",
    )
}

fn route(d: &Value) -> R {
    let art = cases(d, "kind-switch");
    need(
        art.iter()
            .any(|c| c.1.contains("kind.art == \"pr\"") && c.2 == "pr-after-answer"),
        "art-weiche has no pr case",
    )?;
    need(
        call(d, "pr-after-answer") == "pr-gate",
        "pr-nach-antwort is not pr-gate",
    )?;
    need(
        with(d, "pr-after-answer", "deadline_days") == "${ .input.deadline_days // 14 }",
        "time limit is not 14 days",
    )?;
    let red = case_to(d, "pr-switch", "pr-red").ok_or("pr-weiche never goes to pr-rot")?;
    for w in ["pr_tor == null", "frei != true", "fundstellen // []"] {
        need(red.contains(w), &format!("pr-weiche: {w} missing"))?;
    }
    need(
        cases(d, "pr-switch")
            .iter()
            .any(|c| c.1.is_empty() && c.2 == "continue"),
        "pr-weiche has no way on",
    )?;
    need(field(d, "pr-red", "then") == "end", "pr-rot does not end")?;
    need(
        field(d, "record", "then") == "end",
        "the issue path does not end",
    )?;
    need(
        step(d, "pr-red").is_some_and(|s| s["set"]["status"] == "held-back"),
        "pr-rot is not held back",
    )?;
    for (n, to, w) in [
        ("pr-ai-switch", "ai-rejected", "fundstellen == null"),
        ("pr-duplicates-switch", "rejected", "treffer == null"),
        ("pr-text-switch", "pr-red", "hits == null"),
        ("pr-preview-switch", "rejected", "vorschau_ok != true"),
    ] {
        let when = case_to(d, n, to).ok_or(format!("{n} never goes to {to}"))?;
        need(when.contains(w), &format!("{n}: {w} missing"))?;
        need(
            cases(d, n)
                .iter()
                .any(|c| c.1.is_empty() && c.2 == "continue"),
            &format!("{n} has no way on"),
        )?;
    }
    Ok(())
}

fn gates_and_attitude(d: &Value) -> R {
    for (p, i) in SAME_CALL {
        need(
            !call(d, p).is_empty() && call(d, p) == call(d, i),
            &format!("{p} is not the call of {i}"),
        )?;
    }
    need(
        call(d, "pr-copy-block") == call(d, "copy-block"),
        "pr-kopierblock is not copy-block",
    )?;
    // Blinc: no AI note; every other target: the note by the rules of the target
    let blinc = case_to(d, "pr-stance-switch", "pr-without-note").ok_or("no Blinc way")?;
    need(
        blinc.contains("upstream == \"blinc\""),
        "the Blinc condition is missing",
    )?;
    need(
        field(d, "pr-with-note", "then") == "pr-duplicates",
        "pr-mit-vermerk falls into pr-ohne-vermerk",
    )?;
    need(
        step(d, "pr-without-note").is_some_and(|s| s["set"]["ki"] == false),
        "pr-ohne-vermerk does not set false",
    )?;
    let ex = |n: &str| step(d, n).map_or_else(String::new, |s| s["export"]["as"].to_string());
    need(
        ex("pr-without-note").contains("vermerk: ."),
        "pr-ohne-vermerk exports no vermerk",
    )?;
    need(
        ex("pr-with-note").contains("vermerk: ."),
        "pr-mit-vermerk exports no vermerk",
    )?;
    let mit = step(d, "pr-with-note").map_or_else(String::new, |s| s["set"]["ki"].to_string());
    need(
        mit.contains("$context.ai_notice == true"),
        "pr-mit-vermerk ignores ki_hinweis",
    )?;
    need(
        with(d, "pr-text-gate", "ai_notice") == "${ $context.note.ki }",
        "text gate does not use note.ki",
    )?;
    need(
        with(d, "pr-text-gate", "draft") == "${ .input.pr_text }",
        "text gate checks another text",
    )?;
    need(
        with(d, "pr-copy-block", "draft") == "${ .input.pr_text }",
        "copy block of another text",
    )?;
    need(
        with(d, "pr-rules", "target") == "${ $context.target }",
        "pr-regeln without the rules of the target",
    )
}

fn human(d: &Value) -> R {
    need(
        call(d, "pr-approval") == "approve",
        "pr-freigabe is not approve",
    )?;
    need(
        meta(d, "pr-approval", "actor") == "human" && meta(d, "pr-approval", "gate") == "human",
        "pr-freigabe is not human",
    )?;
    need(
        with(d, "pr-approval", "block") == "${ $context.block }",
        "approval of another text than the copy block",
    )?;
    need(
        call(d, "pr-hand-text") == "hand-text",
        "pr-hand-text is not hand-text",
    )?;
    need(
        field(d, "pr-hand-text", "if") == "${ $context.approved.ja == true }",
        "pr-hand-text without the YES",
    )?;
    need(
        field(d, "pr-hand-text", "then") == "end",
        "pr-hand-text does not end",
    )?;
    need(
        meta(d, "pr-hand-text", "actor") == "human",
        "pr-hand-text is not human",
    )?;
    need(
        with(d, "pr-hand-text", "block") == "${ $context.block }",
        "hand-text of another text",
    )?;
    for n in super::model::names(d)
        .iter()
        .filter(|n| n.starts_with("pr-"))
    {
        need(
            !["send-issue", "choose-channel", "blinc-channel"].contains(&call(d, n)),
            &format!("{n} sends"),
        )?;
    }
    Ok(())
}

pub fn pr_ok(d: &Value) -> R {
    chain(d)?;
    route(d)?;
    gates_and_attitude(d)?;
    human(d)?;
    exact_ok(d)?;
    jumps_ok(d)
}

/// `cut` is connected with `ask` and `record`.
pub fn cut_ok(d: &Value) -> R {
    need(
        meta(d, "cut", "gate") == "strategy-ok",
        "cut has no gate strategie-ok",
    )?;
    let ex = step(d, "cut").map_or_else(String::new, |s| s["export"]["as"].to_string());
    need(ex.contains("cut: ."), "cut does not write $context.cut")?;
    for n in ["ask", "record"] {
        let f = field(d, n, "if");
        need(
            f.contains("$context.cut.open") && f.contains("$context.verdict.open"),
            &format!("{n} does not react to cut.open"),
        )?;
    }
    need(
        with(d, "record", "cut") == "${ $context.cut }",
        "record does not get the cut",
    )?;
    exact_cut_ok(d)?;
    need(pos(d, "cut") < pos(d, "ask"), "cut after ask")
}
