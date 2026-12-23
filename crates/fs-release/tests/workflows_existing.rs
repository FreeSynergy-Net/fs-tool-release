//! Pattern: none (test). Rule of the user: before anything is built, look whether it exists or is only extended. The step `vorhanden-pruefen` is the FIRST
//! step of `scaffold-extract`, `module-new`, `kit-new`, `base-version`, `frontend-rebuild` and `style-new`, its result `befund` needs a proof (gate) and is read by the next
//! step. Counter-tests on changed copies (not first, no proof check, `befund` not read).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::flowcheck::again_ok;
use support::workflows::{in_order, read, step_body, step_names};

/// (flow, escalation, the step that reads `befund`).
const FLOWS: [(&str, &str, &str); 6] = [
    ("scaffold-extract", "escalation", "state"),
    ("module-new", "escalation", "user-check"),
    ("kit-new", "escalation", "user-check"),
    ("base-version", "base-version-escalation", "name-check"),
    ("frontend-rebuild", "rebuild-escalation", "texts-step"),
    ("style-new", "escalation", "dossier"),
];

fn ok(t: &str, esc: &str, reader: &str) -> bool {
    let names = step_names(t);
    let first = step_body(t, "existing-check");
    let check = step_body(t, "existing-check-check");
    names.first().is_some_and(|n| n == "existing-check")
        && in_order(
            t,
            &[
                "existing-check",
                "existing-check-check",
                "existing-check-again",
                reader,
            ],
        )
        && first.contains("MANDATORY FIRST STEP")
        && first.contains("INVENTUR-*.md")
        && first.contains("{ finding: . }")
        && first.contains("`new` only WITH a reason and proof")
        && check.contains("call: finding-evidence:")
        && check.contains("without proof is RED")
        && again_ok(t, "existing-check-again", "existing-check", esc)
        && step_body(t, reader).contains("$context.finding")
}

fn passes(t: &str, esc: &str, reader: &str) -> bool {
    std::panic::catch_unwind(|| ok(t, esc, reader)).unwrap_or(false)
}

#[test]
fn existing_check_is_the_first_step_with_a_proof_gate_and_is_read_by_the_next_step() {
    for (f, esc, reader) in FLOWS {
        assert!(ok(&read(f), esc, reader), "{f}");
    }
}

#[test]
fn counter_not_first_no_proof_check_not_read_and_no_inventory_are_caught() {
    for (f, esc, reader) in FLOWS {
        let t = read(f);
        let bad = |x: String, why: &str| assert!(x != t && !passes(&x, esc, reader), "{f}: {why}");
        bad(
            t.replace("  - existing-check-check:", "  - vorhanden-belegen:"),
            "no check step",
        );
        bad(
            t.replace("without proof is RED", "is fine"),
            "proof not required",
        );
        bad(
            t.replace("call: finding-evidence:", "call: x:"),
            "no gate script",
        );
        bad(t.replace("INVENTUR-*.md", "x"), "no inventory");
        let body = step_body(&t, reader);
        bad(
            t.replace(&body, &body.replace("$context.finding", "x")),
            "befund not read",
        );
        bad(
            t.replace(
                "do:\n  - existing-check:",
                "do:\n  - zuerst:\n      then: continue\n  - existing-check:",
            ),
            "not first",
        );
    }
}

#[test]
fn counter_the_round_limit_must_be_exactly_three() {
    // review of pflege 9: `>= 3` changed to `>= 30` stayed green when only `contains(">= 3")` was asked
    for (f, esc, reader) in FLOWS {
        let t = read(f);
        let again = step_body(&t, "existing-check-again");
        for wrong in [">= 30 }", ">= 2 }", ">= 300 }"] {
            let bad = t.replace(&again, &again.replace(">= 3 }", wrong));
            assert!(bad != t && !passes(&bad, esc, reader), "{f} {wrong}");
        }
    }
    let t = read("kit-new");
    let again = step_body(&t, "standard-check-again");
    let bad = t.replace(&again, &again.replace(">= 3 }", ">= 30 }"));
    assert!(
        bad != t
            && !support::flowcheck::again_ok(
                &bad,
                "standard-check-again",
                "standard-check",
                "escalation"
            )
    );
}
