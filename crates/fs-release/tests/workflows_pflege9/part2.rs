use super::*;

pub(super) fn cleanup(t: &str) -> bool {
    order(
        t,
        &[
            "remote-state",
            "merged-prove",
            "local-lists",
            "podman-lists",
            "stays-list",
            "lists-check",
            "lists-switch",
            "script-generate",
            "script-check",
            "script-switch",
            "user-runs-out",
            "escalation",
        ],
    ) && has(t, "remote-state", &["ls-remote", "read only"])
        && has(
            t,
            "merged-prove",
            &["--is-ancestor", "git cherry", "unklar"],
        )
        && has(t, "local-lists", &["review-*", "wt/*", "target"])
        && has(
            t,
            "podman-lists",
            &["Anonymous volumes", "BLEIBT", "never put on a list"],
        )
        && has(
            t,
            "stays-list",
            &["`weg`", "`bleibt`", "when in doubt it goes to `bleibt`"],
        )
        && has(
            t,
            "lists-check",
            &["ONE complete name", "no `*`", "missing proof is red"],
        )
        && loop_ends(t, "lists-switch", "stays-list")
        && has(
            t,
            "script-generate",
            &[
                "WRITES (does not run)",
                "fuer-nutzer.md",
                "`--dry-run`",
                "no placeholder, no glob",
                "absolute path",
                "TEXT inside this script",
                "NEVER run by the agent",
            ],
        )
        && has(
            t,
            "script-check",
            &[
                "shellcheck",
                "AFTER this static check is green",
                "ONLY with `--dry-run`",
                "NEVER",
                "SANDBOX",
                "temporary HOME",
                "no SSH agent",
                "GIT_TERMINAL_PROMPT=0",
                "no push remote",
                "does not run at all",
            ],
        )
        && loop_ends(t, "script-switch", "script-generate")
        && actor(t, "user-runs-out") == "human"
        && step_body(t, "user-runs-out").contains("gate: human")
        && step_body(t, "user-runs-out").contains("agents delete nothing")
        && ends(t, "user-runs-out")
        && ends(t, "escalation")
        && no_removal_by_agents(t)
}

#[test]
fn cleanup_makes_a_list_and_a_user_script_and_the_agents_delete_nothing() {
    let t = read("branches-aufraeumen");
    assert!(cleanup(&t));
    assert!(no_removal_by_agents(&t));
    assert!(t.contains("DELETE NOTHING") && t.contains("never worked around"));
}

#[test]
fn counter_cleanup_mutants_are_caught() {
    let t = read("branches-aufraeumen");
    // a removal action of an agent or a machine anywhere in the flow
    for (step, add) in [
        (
            "stays-list",
            " Then it runs git push --delete on every entry.",
        ),
        (
            "podman-lists",
            " Then it runs podman volume rm on the rest.",
        ),
        ("local-lists", " Then it removes the folders with rm -rf."),
        ("remote-state", " Then it deletes the merged branches."),
        ("lists-check", " Then it runs the script with --apply."),
    ] {
        let body = step_body(&t, step);
        let mut mutated = body.clone();
        mutated.insert_str(mutated.rfind('"').unwrap(), add);
        let bad = t.replacen(&body, &mutated, 1);
        assert_ne!(bad, t, "{step}");
        assert!(!no_removal_by_agents(&bad), "{step}");
        assert!(!cleanup(&bad), "{step}");
    }
    // the user step done by an agent
    let human = step_body(&t, "user-runs-out");
    let ai = human.replacen("actor: human", "actor: ai", 1);
    assert!(!cleanup(&t.replacen(&human, &ai, 1)));
    assert!(!cleanup(&without(&t, "script-check")));
    assert!(!cleanup(&move_after(
        &t,
        "user-runs-out",
        "script-generate"
    )));
    assert!(!cleanup(
        &t.replace("ONLY with `--dry-run`", "with the apply flag")
    ));
    assert!(!cleanup(
        &t.replace("no placeholder, no glob", "short names")
    ));
    assert!(!cleanup(&t.replacen("      then: end\n", "", 1)));
    assert_red("branches-aufraeumen", "no step of this flow", |x| {
        x.replacen("then: stays-list", "then: nirgends", 1)
    });
}

// ---------------------------------------------------------------- menschen-aufnahme

/// Every consent, vote and release is a `human` step with `gate: human`; the agent steps only prepare and report.
pub(super) fn consents_by_people(t: &str) -> bool {
    let people = [
        "consent-data",
        "role-clarify",
        "vote",
        "admin-approval",
        "privacy-notice",
        "invitation-send",
    ];
    let ai_steps: Vec<String> = step_names(t)
        .into_iter()
        .filter(|s| actor(t, s) == "ai")
        .collect();
    people.iter().all(|s| {
        has_step(t, s) && actor(t, s) == "human" && step_body(t, s).contains("gate: human")
    }) && ai_steps == ["welcome-prepare", "intake-evidence"]
}

pub(super) fn onboarding(t: &str) -> bool {
    order(
        t,
        &[
            "details-admit",
            "consent-data",
            "consent-switch",
            "data-check",
            "details-switch",
            "role-clarify",
            "access-read",
            "access-switch",
            "door",
            "vote",
            "admin-approval",
            "entry-switch",
            "welcome-prepare",
            "assent-check",
            "assent-switch",
            "privacy-notice",
            "notice-switch",
            "invitation-send",
            "intake-evidence",
            "without-consent",
            "without-access",
            "escalation",
        ],
    ) && consents_by_people(t)
        && ["door", "vote", "admin-approval"]
            .iter()
            .all(|s| has(t, s, &["{ entry: . }", "`frei`"]))
        && has(
            t,
            "entry-switch",
            &[
                "$context.access.art != \"open\"",
                "$context.entry.frei != true",
                "then: without-access",
            ],
        )
        && actor(t, "without-access") == "human"
        && ends(t, "without-access")
        && has(
            t,
            "details-admit",
            &["themselves", "nothing is looked up"],
        )
        && has(
            t,
            "consent-switch",
            &["then: without-consent", "gegeben != true"],
        )
        && has(
            t,
            "data-check",
            &["no labelling", "NOT dropped silently"],
        )
        && loop_ends(t, "details-switch", "details-admit")
        && has(t, "door", &["no AI", "never an account of a person"])
        && has(
            t,
            "welcome-prepare",
            &[
                "[KEINE-ZUSTIMMUNG-IM-NAMEN-DES-NUTZERS]",
                "sends nothing",
                "STOP-AI",
            ],
        )
        && has(
            t,
            "assent-check",
            &["`human` as the actor", "written by an agent"],
        )
        && loop_ends(t, "assent-switch", "welcome-prepare")
        && has(t, "privacy-notice", &["themselves", "STOP-AI"])
        && has(
            t,
            "notice-switch",
            &["then: without-consent", "gesehen != true"],
        )
        && has(t, "invitation-send", &["the agent sends nothing"])
        && ends(t, "intake-evidence")
        && ends(t, "without-consent")
        && ends(t, "escalation")
}

#[test]
fn onboarding_takes_consent_only_from_the_person() {
    let t = read("menschen-aufnahme");
    assert!(onboarding(&t));
    assert!(t.contains("KEINE-ZUSTIMMUNG-IM-NAMEN-DES-NUTZERS") && t.contains("People first"));
}
