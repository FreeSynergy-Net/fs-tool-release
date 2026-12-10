use super::*;

pub(super) fn has_step(text: &str, step: &str) -> bool {
    step_names(text).iter().any(|n| n == step)
}

pub(super) fn has(text: &str, step: &str, phrases: &[&str]) -> bool {
    has_step(text, step) && {
        let body = step_body(text, step);
        phrases.iter().all(|p| body.contains(p))
    }
}

pub(super) fn actor(text: &str, step: &str) -> String {
    step_body(text, step)
        .lines()
        .find_map(|l| l.trim().strip_prefix("freesynergy.net:actor: "))
        .unwrap_or("")
        .to_string()
}

pub(super) fn ends(text: &str, step: &str) -> bool {
    has_step(text, step) && step_body(text, step).contains("\n      then: end\n")
}

/// Write words that must not be in the watch text (the watch reads with GET only).
pub(super) const WRITE_WORDS: [&str; 14] = [
    "POST",
    "PATCH",
    "DELETE",
    "PUT ",
    "--method",
    "-X ",
    "--input",
    "gh issue comment",
    "gh pr comment",
    "gh pr review",
    "gh issue create",
    "gh pr create",
    "gh pr merge",
    "-f body",
];

pub(super) fn read_only(text: &str) -> bool {
    WRITE_WORDS.iter().all(|w| !text.contains(w))
}

/// The calls of the sub-workflow are a FIXED list (a new call that writes at the upstream is red until the list is changed on purpose).
pub(super) const CALLS: [&str; 11] = [
    "read-upstream-list",
    "upstream-reachable",
    "fetch-upstream",
    "filter-new-comments",
    "add-cards",
    "draft-answer-ai",
    "text-gate",
    "report-drafts",
    "approve",
    "hand-to-helper",
    "remember-check",
];

pub(super) fn fixed_calls(t: &str) -> bool {
    let calls: Vec<&str> = t
        .lines()
        .filter_map(|l| l.trim().strip_prefix("call: "))
        .collect();
    calls.len() == CALLS.len()
        && calls.iter().all(|c| {
            c.strip_suffix(":0.0.18@fs")
                .is_some_and(|name| CALLS.contains(&name))
        })
}

fn watch_first(t: &str) -> bool {
    in_order(
        t,
        &[
            "list-read",
            "reachable-check",
            "reachable-switch",
            "fetch",
            "fetch-switch",
            "new-filter",
            "new-switch",
            "cards-create",
            "draft",
            "draft-check",
            "draft-switch",
            "report",
            "approval-user",
            "approval-switch",
            "send",
            "remember",
            "yellow-report",
            "escalation",
        ],
    ) && has(
        t,
        "list-read",
        &["Reported upstream", "No number is invented"],
    ) && has(t, "reachable-check", &["GET", "HTTP 403"])
        && has(
            t,
            "reachable-switch",
            &["reachable.ok != true", "then: yellow-report"],
        )
        && has(
            t,
            "fetch",
            &[
                "GET only",
                "issues/<n>/comments",
                "pulls/<n>/comments",
                "pulls/<n>/reviews",
                "mergeable",
                "No write call",
            ],
        )
        && has(
            t,
            "fetch-switch",
            &["$context.fetched == null", "then: yellow-report"],
        )
        && has(
            t,
            "new-filter",
            &[
                "ANOTHER person",
                "without upper/lower case",
                "`created_at` is later than `last_check` OR its id is not in the remembered list",
            ],
        )
        && has(
            t,
            "new-switch",
            &[
                "$context.new == null",
                "then: yellow-report",
                "then: remember",
            ],
        )
        && has(
            t,
            "cards-create",
            &[
                "timeout 15 fs-tasks list",
                "no double",
                "--project bahn5-crates --as upstream-watch",
                "Blinc: Antwort auf #<n>",
            ],
        )
        && has(
            t,
            "draft",
            &[
                "at most 5 sentences",
                "ANTWORT-<n>-<datum>.md",
                "sends nothing",
            ],
        )
}

fn watch_rest(t: &str) -> bool {
    has(t, "draft-check", &["NO AI words", "at most 5 sentences"])
        && has(
            t,
            "draft-switch",
            &["- runden:", ">= 3", "then: escalation", "then: draft"],
        )
        && has(t, "report", &["b7", "Nothing is sent"])
        && actor(t, "approval-user") == "human"
        && step_body(t, "approval-user").contains("gate: human")
        && has(
            t,
            "approval-switch",
            &[
                "$context.approved.ja == true",
                "then: send",
                "then: remember",
            ],
        )
        && actor(t, "send") == "human"
        && has(
            t,
            "send",
            &["INSTRUCTION to the helper", "sends nothing itself"],
        )
        && has(
            t,
            "yellow-report",
            &[
                "status: yellow",
                "Upstream nicht erreichbar",
                "NEVER silently green",
            ],
        )
        && ends(t, "yellow-report")
        && ends(t, "remember")
        && ends(t, "escalation")
        && read_only(t)
        && fixed_calls(t)
}

pub(super) fn watch(t: &str) -> bool {
    watch_first(t) && watch_rest(t)
}

pub(super) fn due_step(t: &str) -> bool {
    in_order(t, &["upstream-start", "upstream-due", "upstream-watch"])
        && has(
            t,
            "upstream-due",
            &[
                "upstream.last_check",
                "> 7200",
                "== null",
                "then: upstream-watch",
                "older than 2 hours",
            ],
        )
        && has(
            t,
            "upstream-watch",
            &[
                "name: upstream-watch",
                "YELLOW",
                "Upstream nicht erreichbar",
                "YES of the user",
                "{ upstream: ($context.upstream + .) }",
            ],
        )
        && actor(t, "upstream-watch") == "machine"
        && step_body(t, "upstream-watch").contains("      run:\n        workflow:\n")
        && read_only(&step_body(t, "upstream-due"))
        && read_only(&step_body(t, "upstream-watch"))
}

#[test]
fn the_watch_reads_only_makes_cards_and_drafts_and_the_helper_sends_after_the_yes() {
    let t = read("upstream-watch");
    assert!(watch(&t));
    assert!(t.contains("[FEHLENDE-DATENQUELLE-MELDEN]"));
    // the user's approval stands before the sending, the sending is the last action before the remember step
    assert!(in_order(&t, &["approval-user", "approval-switch", "send"]));
}

#[test]
fn the_step_is_in_both_round_workflows_with_the_repeat_condition_and_in_the_report() {
    for f in ["coordinator-round", "pipelines"] {
        let t = read(f);
        assert!(due_step(&t), "{f}");
        assert!(
            has_step(&t, "upstream-watch")
                && step_names(&t)
                    .iter()
                    .filter(|n| *n == "upstream-watch")
                    .count()
                    == 1,
            "{f}"
        );
    }
    let k = read("coordinator-round");
    assert!(step_body(&k, "report").contains("upstream: ${ $context.upstream }"));
    assert!(in_order(
        &k,
        &[
            "red-check",
            "upstream-due",
            "upstream-watch",
            "counter-start"
        ]
    ));
    let b = read("pipelines");
    assert!(step_body(&b, "message").contains("upstream: ${ $context.upstream }"));
    assert!(in_order(
        &b,
        &["slots-switch", "upstream-due", "upstream-watch", "message"]
    ));
}
