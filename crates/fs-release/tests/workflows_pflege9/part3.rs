use super::*;

#[test]
fn counter_onboarding_mutants_are_caught() {
    let t = read("menschen-aufnahme");
    for step in [
        "consent-data",
        "privacy-notice",
        "vote",
        "invitation-send",
    ] {
        let body = step_body(&t, step);
        let ai = body.replacen("actor: human", "actor: ai", 1);
        assert_ne!(ai, body);
        assert!(!onboarding(&t.replacen(&body, &ai, 1)), "{step}");
    }
    assert!(!onboarding(&without(&t, "consent-switch")));
    assert!(!onboarding(&without(&t, "assent-check")));
    assert!(!onboarding(&move_after(
        &t,
        "privacy-notice",
        "invitation-send"
    )));
    assert!(!onboarding(&move_after(
        &t,
        "consent-data",
        "data-check"
    )));
    assert!(!onboarding(&t.replace("NOT dropped silently", "dropped")));
    assert!(!onboarding(
        &t.replace("then: without-consent", "then: continue")
    ));
    assert!(!onboarding(
        &t.replace("[KEINE-ZUSTIMMUNG-IM-NAMEN-DES-NUTZERS]", "[X]")
    ));
    assert!(!onboarding(&t.replace(">= 3", ">= 7")));
}

// ---------------------------------------------------------------- upstream-anfrage (extended)

pub(super) fn request(t: &str) -> bool {
    order(
        t,
        &[
            "kind-check",
            "kind-switch",
            "prove",
            "proven-switch",
            "duplicates",
            "duplicates-switch",
            "ticket",
            "draft",
            "rules",
            "text-gate",
            "back-to-draft",
            "blinc-channel",
            "approval",
            "choose-channel",
            "send",
            "hand-text",
            "link-into-ticket",
            "record",
            "rejected",
            "escalation",
        ],
    ) && has(
        t,
        "kind-check",
        &["only an `issue`", "pull request", "comment"],
    ) && has(t, "kind-switch", &["then: rejected"])
        && has(t, "prove", &["PROVES", "reproduction", "source"])
        && has(t, "proven-switch", &["then: rejected", "belegt != true"])
        && has(t, "duplicates", &["READ ONLY", "no comment", "no new issue"])
        && has(
            t,
            "duplicates-switch",
            &[
                "then: rejected",
                "no comment is written",
                "$context.duplicates.treffer == null",
            ],
        )
        && has(t, "ticket", &["git-bug", "OUR repo", "`id`"])
        && has(
            t,
            "draft",
            &["$context.ticket.id", "English", "NO AI words"],
        )
        && has(
            t,
            "text-gate",
            &["ENGLISH", "NO AI words", "e-mail address", "git-bug id"],
        )
        && has(
            t,
            "back-to-draft",
            &[
                "textcheck.hits",
                "$context.rules.hits == null",
                "$context.textcheck.hits == null",
                "- runden:",
                ">= 3",
                "then: escalation",
                "then: draft",
            ],
        )
        && request_send(t)
}

/// The channel, approval and send part of `upstream-anfrage`.
fn request_send(t: &str) -> bool {
    has(
        t,
        "blinc-channel",
        &[
            "(98)",
            "`git-bug`",
            "no pull request",
            "no comment",
            "upstream == \"blinc\"",
        ],
    ) && has(
        t,
        "approval",
        &[
            "actor: human",
            "upstream == \"blinc\" and .input.sender == \"bot\"",
        ],
    ) && has(
        t,
        "choose-channel",
        &["upstream == \"blinc\" and .input.sender == \"bot\""],
    ) && has(t, "send", &["helper of the strategy", "never calls gh"])
        && has(t, "send", &["without a YES, by rule 98"])
        && t.contains("parameters upstream, evidence, art, absender`")
        && [
            "kind",
            "proven",
            "duplicates",
            "ticket",
            "textcheck",
            "channel",
        ]
        .iter()
        .all(|k| t.contains(&format!("{{ {k}: . }}")))
        && actor(t, "send") == "machine"
        && ends(t, "record")
        && ends(t, "rejected")
        && ends(t, "escalation")
        && no_pr_calls(t)
}

/// The calls of the flow are a FIXED list (a new call, e.g. one that opens a pull request or writes a comment, is red until the list is changed on purpose).
pub(super) const CALLS: [&str; 20] = [
    "pr-gate",
    "request-kind",
    "target-rules",
    "first-contact-read",
    "ai-note-decide",
    "first-contact-note",
    "copy-block",
    "prove-ai",
    "search-duplicates-ai",
    "git-bug-ticket",
    "draft-issue",
    "upstream-rules",
    "text-gate",
    "blinc-channel",
    "approve",
    "choose-channel",
    "send-issue",
    "hand-text",
    "ticket-link",
    "note-history",
];

pub(super) fn no_pr_calls(t: &str) -> bool {
    let calls: Vec<&str> = t
        .lines()
        .filter_map(|l| l.trim().strip_prefix("call: "))
        .collect();
    !calls.is_empty()
        && calls.iter().all(|c| {
            c.strip_suffix(":0.0.18@fs")
                .is_some_and(|name| CALLS.contains(&name))
        })
}

#[test]
fn upstream_request_is_proven_checked_for_duplicates_and_without_pr_or_comment() {
    let t = read("upstream-anfrage");
    assert!(request(&t));
    assert!(t.contains("NEVER a pull request and NEVER a comment"));
}

#[test]
fn counter_upstream_request_mutants_are_caught() {
    let t = read("upstream-anfrage");
    assert!(!request(&without(&t, "duplicates")));
    assert!(!request(&without(&t, "prove")));
    assert!(!request(&without(&t, "text-gate")));
    assert!(!request(&without(&t, "blinc-channel")));
    assert!(!request(&without(&t, "ticket")));
    assert!(!request(&move_after(&t, "send", "kind-check")));
    assert!(!request(&move_after(&t, "text-gate", "approval")));
    assert!(!request(&t.replace("textcheck.hits", "textcheck.none")));
    assert!(!request(&t.replace("NO AI words", "short words")));
    assert!(!request(&t.replace("ENGLISH", "any language")));
    assert!(!request(&t.replacen(
        "then: rejected",
        "then: continue",
        1
    )));
    assert!(!request(&t.replace(
        "and .input.sender == \"bot\") | not",
        "and .input.sender == \"x\") | not"
    )));
    // a pull request or a comment step
    assert!(!request(
        &t.replace("call: send-issue:", "call: comment-issue:")
    ));
    assert!(!request(&t.replace(
        "call: search-duplicates-ai:",
        "call: pull-request-ai:"
    )));
    assert!(!request(&t.replacen("      then: end\n", "", 1)));
    assert_red("upstream-anfrage", "no step of this flow", |x| {
        x.replacen("then: rejected", "then: nirgends", 1)
    });
}

#[test]
fn every_new_flow_keeps_the_escalation_after_three_rounds() {
    for f in [
        "stoerung-diagnose",
        "branches-aufraeumen",
        "menschen-aufnahme",
        "upstream-anfrage",
    ] {
        let t = read(f);
        assert!(has_step(&t, "escalation"), "{f}");
        assert!(t.contains(">= 3") && t.contains("runde"), "{f}");
        assert_eq!(
            step_names(&t).iter().filter(|n| *n == "escalation").count(),
            1,
            "{f}"
        );
    }
}

#[test]
fn counter_cleanup_dry_run_only_after_the_static_check_in_a_sandbox() {
    let t = read("branches-aufraeumen");
    assert!(cleanup(&t));
    for (a, b) in [
        ("SANDBOX", "folder"),
        ("GIT_TERMINAL_PROMPT=0", "nothing"),
        ("AFTER this static check is green", "at once"),
        ("no SSH agent", "an SSH agent"),
        ("does not run at all", "runs anyway"),
    ] {
        assert!(!cleanup(&t.replace(a, b)), "{a}");
    }
}

#[test]
fn counter_onboarding_the_way_in_must_let_the_person_in() {
    let t = read("menschen-aufnahme");
    assert!(onboarding(&t));
    assert!(!onboarding(&without(&t, "entry-switch")));
    assert!(!onboarding(&without(&t, "without-access")));
    assert!(!onboarding(&t.replacen("{ entry: . }", "{ x: . }", 1)));
    assert!(!onboarding(
        &t.replace("$context.entry.frei != true", "false")
    ));
    assert!(!onboarding(&move_after(
        &t,
        "entry-switch",
        "invitation-send"
    )));
    assert_red("menschen-aufnahme", "no step of this flow", |x| {
        x.replacen("then: without-access", "then: nirgends", 1)
    });
}
