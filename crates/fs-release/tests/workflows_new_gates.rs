//! Pattern: none (test). The new gates of `upstream-request` (sender, preview, first contact, AI stance, send only by a human),
//! each with counter-tests on changed copies. The flow order and the older rules are in `workflows_new.rs`.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{read, step_body, step_names};

fn position(text: &str, step: &str) -> usize {
    step_names(text)
        .iter()
        .position(|n| n == step)
        .unwrap_or_else(|| panic!("no step {step}"))
}

// ------------------------------------------------------------------ upstream-anfrage: the gates of the texts to the outside

fn has_all(body: &str, needles: &[&str]) -> bool {
    needles.iter().all(|n| body.contains(n))
}

/// `absender-weiche`: the bot is refused at the first contact, at Kanidm, at a target that refuses AI and without `ziel.bot`; before the draft.
fn sender_gate(t: &str) -> bool {
    has_all(
        &step_body(t, "sender-switch"),
        &[
            ".input.sender == \"bot\"",
            "$context.first_contact.existing != true",
            ".input.upstream == \"kanidm\"",
            "$context.target.ai == \"abgelehnt\"",
            "$context.target.bot != \"erlaubt\"",
            "then: rejected",
        ],
    ) && position(t, "first-contact-read") < position(t, "sender-switch")
        && position(t, "sender-switch") < position(t, "draft")
}

/// `vorschau-weiche`: without a checked preview nothing goes on; it stands between the copy block and every way out.
fn preview_gate(t: &str) -> bool {
    has_all(
        &step_body(t, "preview-switch"),
        &["$context.block.preview_ok != true", "then: rejected"],
    ) && position(t, "copy-block") < position(t, "preview-switch")
        && position(t, "preview-switch") < position(t, "approval")
        && position(t, "preview-switch") < position(t, "send")
}

/// `erstkontakt-lesen` before the AI-note decision and the draft; `erstkontakt-vermerken` only after BOTH ways to send.
fn first_contact_memory(t: &str) -> bool {
    position(t, "first-contact-read") < position(t, "ai-stance-switch")
        && position(t, "ai-stance-switch") < position(t, "ai-notice")
        && position(t, "ai-notice") < position(t, "draft")
        && position(t, "send") < position(t, "first-contact-note")
        && position(t, "hand-text") < position(t, "first-contact-note")
        && step_body(t, "first-contact-read").contains("actor: machine")
        && step_body(t, "first-contact-note").contains("actor: machine")
}

/// `ki-haltung-weiche`: unread rules or an unknown value stop; a target that refuses AI does NOT stop here (the draft is prepared).
fn ai_stance_gate(t: &str) -> bool {
    let b = step_body(t, "ai-stance-switch");
    has_all(
        &b,
        &[
            "$context.target.fundstellen == null",
            "($context.target.fundstellen | length) == 0",
            "then: ai-rejected",
        ],
    ) && !b.contains("nutzerwort_ki")
        && !b.contains("$context.target.ai == \"abgelehnt\"")
}

/// `send` is blocked by `if:` for Kanidm, targets that refuse AI and a human sender without the YES; `hand-text` takes over; the approval
/// is skipped only for the bot at Blinc, and a human at Blinc keeps approval and the channel choice.
fn send_only_by_a_human_where_refused(t: &str) -> bool {
    has_all(
        &step_body(t, "send"),
        &[
            "if: '${ $context.channel != \"direct\"",
            ".input.upstream != \"kanidm\"",
            "$context.target.ai != \"abgelehnt\"",
            ".input.sender == \"bot\" or $context.approved.ja == true",
        ],
    ) && has_all(
        &step_body(t, "hand-text"),
        &[
            ".input.upstream == \"kanidm\"",
            "$context.target.ai == \"abgelehnt\"",
        ],
    ) && has_all(
        &step_body(t, "approval"),
        &[
            "(.input.upstream == \"blinc\" and .input.sender == \"bot\") | not",
            "$context + { approved: . }",
        ],
    ) && step_body(t, "choose-channel")
        .contains("(.input.upstream == \"blinc\" and .input.sender == \"bot\") | not")
        && step_body(t, "blinc-channel")
            .contains(".input.upstream == \"blinc\" and .input.sender == \"bot\"")
}

/// Blinc has a line in the first-contact list, otherwise the bot path of rule 98 would always be refused.
fn blinc_in_the_list() -> bool {
    std::fs::read_to_string(support::workflows::root().join("workflows/upstream-first-contact.txt"))
        .unwrap()
        .lines()
        .any(|l| l.starts_with("project-blinc/Blinc ") && l.contains("erstkontakt="))
}

#[test]
fn upstream_anfrage_new_gates_hold() {
    let t = read("upstream-request");
    assert!(sender_gate(&t));
    assert!(preview_gate(&t));
    assert!(first_contact_memory(&t));
    assert!(ai_stance_gate(&t));
    assert!(send_only_by_a_human_where_refused(&t));
    assert!(blinc_in_the_list());
}

fn mutant(t: &str, from: &str, to: &str) -> String {
    assert!(t.contains(from), "{from}");
    let m = t.replacen(from, to, 1);
    assert_ne!(m, t);
    m
}

fn swap(t: &str, a: &str, b: &str) -> String {
    let m = t
        .replacen(&format!("  - {a}:"), "  - tmp:", 1)
        .replacen(&format!("  - {b}:"), &format!("  - {a}:"), 1)
        .replacen("  - tmp:", &format!("  - {b}:"), 1);
    assert_ne!(m, t);
    m
}

#[test]
fn counter_upstream_anfrage_sender_gate_mutants_are_caught() {
    let t = read("upstream-request");
    assert!(!sender_gate(&mutant(
        &t,
        "$context.first_contact.existing != true",
        "false"
    )));
    assert!(!sender_gate(&mutant(
        &t,
        ".input.upstream == \"kanidm\" or ",
        ""
    )));
    assert!(!sender_gate(&mutant(
        &t,
        "$context.target.bot != \"erlaubt\"",
        "false"
    )));
    assert!(!sender_gate(&mutant(
        &t,
        "$context.target.ai == \"abgelehnt\" or $context.first_contact",
        "$context.first_contact"
    )));
    assert!(!sender_gate(&swap(&t, "sender-switch", "draft")));
    assert!(!sender_gate(&swap(
        &t,
        "first-contact-read",
        "sender-switch"
    )));
}

#[test]
fn counter_upstream_anfrage_preview_gate_mutants_are_caught() {
    let t = read("upstream-request");
    assert!(!preview_gate(&mutant(
        &t,
        "$context.block.preview_ok != true",
        "false"
    )));
    assert!(!preview_gate(&swap(&t, "preview-switch", "approval")));
    assert!(!preview_gate(&swap(&t, "preview-switch", "copy-block")));
}

#[test]
fn counter_upstream_anfrage_first_contact_memory_mutants_are_caught() {
    let t = read("upstream-request");
    assert!(!first_contact_memory(&swap(
        &t,
        "first-contact-note",
        "send"
    )));
    assert!(!first_contact_memory(&swap(
        &t,
        "first-contact-note",
        "hand-text"
    )));
    assert!(!first_contact_memory(&swap(
        &t,
        "first-contact-read",
        "draft"
    )));
    assert!(!first_contact_memory(&swap(&t, "ai-notice", "draft")));
    let ai = mutant(
        &step_body(&t, "first-contact-read"),
        "freesynergy.net:actor: machine",
        "freesynergy.net:actor: ai",
    );
    assert!(!first_contact_memory(&t.replacen(
        &step_body(&t, "first-contact-read"),
        &ai,
        1
    )));
}

#[test]
fn counter_upstream_anfrage_ai_stance_gate_mutants_are_caught() {
    let t = read("upstream-request");
    assert!(!ai_stance_gate(&mutant(
        &t,
        "$context.target.fundstellen == null or ",
        ""
    )));
    assert!(!ai_stance_gate(&mutant(
        &t,
        "then: ai-rejected",
        "then: continue"
    )));
    // a refusing target stopped here again (the old behaviour) is red
    assert!(!ai_stance_gate(&mutant(
        &t,
        ") == null }'\n            then: ai-rejected",
        ") == null or $context.target.ai == \"abgelehnt\" }'\n            then: ai-rejected"
    )));
    assert!(!ai_stance_gate(&swap(
        &t,
        "ai-stance-switch",
        "first-contact-read"
    )));
}

#[test]
fn counter_upstream_anfrage_send_is_blocked_for_refusing_targets_and_unread_human_texts() {
    let t = read("upstream-request");
    assert!(!send_only_by_a_human_where_refused(&mutant(
        &t,
        " and .input.upstream != \"kanidm\" and $context.target.ai != \"abgelehnt\"",
        ""
    )));
    assert!(!send_only_by_a_human_where_refused(&mutant(
        &t,
        " and $context.target.ai != \"abgelehnt\"",
        ""
    )));
    assert!(!send_only_by_a_human_where_refused(&mutant(
        &t,
        "(.input.sender == \"bot\" or $context.approved.ja == true)",
        "true"
    )));
    assert!(!send_only_by_a_human_where_refused(&mutant(&t, " or .input.upstream == \"kanidm\" or $context.target.ai == \"abgelehnt\" or ($context.approved", " or ($context.approved")));
    // Blinc with a human sender may not skip the approval (the old `upstream != blinc`)
    assert!(!send_only_by_a_human_where_refused(&t.replace(
        "(.input.upstream == \"blinc\" and .input.sender == \"bot\") | not",
        ".input.upstream != \"blinc\""
    )));
    assert!(!send_only_by_a_human_where_refused(&mutant(
        &t,
        "as: '${ $context + { approved: . } }'",
        "as: '${ $context }'"
    )));
    // Blinc without a line in the list refuses the bot path
    assert!(!blinc_in_the_list_in(
        &std::fs::read_to_string(
            support::workflows::root().join("workflows/upstream-first-contact.txt")
        )
        .unwrap()
        .replace("project-blinc/Blinc ", "project-x/X ")
    ));
}

fn blinc_in_the_list_in(text: &str) -> bool {
    text.lines()
        .any(|l| l.starts_with("project-blinc/Blinc ") && l.contains("erstkontakt="))
}
