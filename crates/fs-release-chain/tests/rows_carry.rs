//! Test of the rebase carry: a head that is the same work as a rowed head, rebased on a newer `main`, inherits the YES; every doubt refuses.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/carry.rs"]
mod carry;
#[path = "support/rows.rs"]
mod rows;
mod support;

use carry::{build, Plan, Rebase};
use rows::{judge, refusal};

fn refused(plan: &Plan, word: &str) {
    let c = build(plan);
    let line = refusal(judge(&c.w, None, &[]));
    assert!(line.contains(word), "{word}: {line}");
}

#[test]
fn a_rebased_head_with_the_same_commits_inherits_the_yes() {
    let c = build(&Plan::default());
    assert_ne!(c.old, c.new);
    let a = judge(&c.w, None, &[]).unwrap();
    assert_eq!(a.proof.approved, c.new);
    let said = a.proof.acknowledged.unwrap();
    assert!(
        said.contains("rebase-carry") && said.contains("CI 4711"),
        "{said}"
    );
    assert!(judge(&c.w, Some("merge-ff"), &[]).is_ok());
}

#[test]
fn a_carry_never_grants_a_tag() {
    let c = build(&Plan::default());
    let line = refusal(judge(&c.w, Some("tag"), &[]));
    assert!(line.starts_with("tag-not-granted"), "{line}");
}

#[test]
fn no_machine_line_means_no_carry() {
    let c = build(&Plan {
        line: "\n",
        ..Plan::default()
    });
    let line = refusal(judge(&c.w, None, &[]));
    assert!(line.starts_with("halt review "), "{line}");
}

#[test]
fn a_line_without_a_run_id_is_refused() {
    for line in [
        "rebase-carry: {old} -> {new}, range-diff =\n",
        "rebase-carry: {old} -> {new}, range-diff =, CI \n",
        "rebase-carry: {old} -> {new}, range-diff =, CI abc\n",
    ] {
        refused(
            &Plan {
                line,
                ..Plan::default()
            },
            "carry-refused: the line names no CI run",
        );
    }
}

#[test]
fn a_changed_commit_is_refused() {
    refused(
        &Plan {
            rebase: Rebase::Changed,
            ..Plan::default()
        },
        "range-diff",
    );
}

#[test]
fn a_commit_on_main_without_a_row_is_refused() {
    refused(
        &Plan {
            skip_main_row: true,
            ..Plan::default()
        },
        "have no row",
    );
}

#[test]
fn a_row_with_a_tag_grant_or_a_condition_does_not_carry() {
    for verdict in [
        "YES to land ff and TAG v0.0.9",
        "YES to land ff, no tag, one condition",
        "YES to land ff, no tag; NOT YET for the rest",
        "YES",
        "YES to land ff, no tag, on fully green CI at exactly this head (security class)",
        "YES to land ff, no tag, on fully green CI at exactly this head; also fine",
        "YES to land ff at exactly this head, once the host lands, no tag",
    ] {
        refused(
            &Plan {
                verdict,
                ..Plan::default()
            },
            "is not a plain",
        );
    }
}

#[test]
fn a_later_row_that_takes_the_old_head_back_or_conditions_the_repo_is_refused() {
    let withdrawn = Plan {
        later: vec!["withdrawn"],
        ..Plan::default()
    };
    refused(&withdrawn, "has no standing YES row");
    for other in ["YES, with one condition", "NOT YET, one MUST"] {
        let plan = Plan {
            later: vec![other],
            ..Plan::default()
        };
        refused(&plan, "carry-refused: a later row");
    }
}

#[test]
fn a_security_class_head_does_not_carry() {
    refused(
        &Plan {
            file: ".github/workflows/x.yml",
            ..Plan::default()
        },
        "class of the head under the new base is security",
    );
}

#[test]
fn class_data_that_cannot_be_read_is_no_carry() {
    refused(
        &Plan {
            seed: false,
            ..Plan::default()
        },
        "carry-class",
    );
}

#[test]
fn an_old_head_without_a_row_cannot_be_carried() {
    let c = build(&Plan::default());
    let text = std::fs::read_to_string(c.w.root().join("verdict.md")).unwrap();
    let mut cut = String::new();
    for line in text.lines() {
        if !line.contains(&c.old[..8]) || line.starts_with("rebase") {
            cut.push_str(line);
            cut.push('\n');
        }
    }
    std::fs::write(c.w.root().join("verdict.md"), cut).unwrap();
    let line = refusal(judge(&c.w, None, &[]));
    assert!(line.contains("has no standing YES row"), "{line}");
}

#[test]
fn notes_with_a_word_of_doubt_do_not_carry() {
    for notes in [
        "read: the diff, lands after the host",
        "read: once more",
        "read: security reading",
        "lands with the next head",
        "one condition",
    ] {
        refused(
            &Plan {
                notes,
                ..Plan::default()
            },
            "is not a plain",
        );
    }
}

#[test]
fn a_plain_row_with_a_class_word_that_is_not_security_carries() {
    let verdict = "YES to land ff at exactly this head on green branch CI, no tag (normal class)";
    let c = build(&Plan {
        verdict,
        ..Plan::default()
    });
    assert!(judge(&c.w, None, &[]).is_ok());
}

#[test]
fn a_merge_commit_in_the_new_range_is_refused() {
    refused(
        &Plan {
            rebase: Rebase::Merged,
            ..Plan::default()
        },
        "holds a merge commit",
    );
}

#[test]
fn a_binary_file_in_the_range_is_refused() {
    refused(
        &Plan {
            file: "blob.bin",
            ..Plan::default()
        },
        "changes a binary file",
    );
}
