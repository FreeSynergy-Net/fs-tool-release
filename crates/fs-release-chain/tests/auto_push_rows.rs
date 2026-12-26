//! `auto-push`: which head a verdict file puts up, and how the rows of the advisors are counted. A row both ways for every rule.

use fs_release_chain::approval::rows::table;
use fs_release_chain::auto_push::{newest_per_repo, plain_landing, Candidate};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const BASE: &str = "cccccccccccccccccccccccccccccccccccccccc";

fn row(repo: &str, head: &str, verdict: &str, by: &str) -> String {
    format!("| {repo} | {head} (c9/x in /srv/work/x, local; 2 commits on {BASE}) | {verdict} | [by Advisor{by}] text |\n")
}

fn candidates(text: &str) -> Vec<Candidate> {
    newest_per_repo(&table(text))
}

#[test]
fn the_newest_head_with_a_landing_yes_is_put_up_with_its_place() {
    let text = row("fs-x", A, "YES to land ff at exactly this head", "1")
        + &row("fs-x", B, "YES to land ff at exactly this head", "2");
    let all = candidates(&text);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].head, B);
    assert_eq!(all[0].branch.as_deref(), Some("c9/x"));
    assert_eq!(
        all[0].dir.as_deref().and_then(|d| d.to_str()),
        Some("/srv/work/x")
    );
    assert_eq!(all[0].base.as_deref(), Some(BASE));
}

#[test]
fn a_collect_a_content_yes_and_a_tag_row_do_not_put_a_head_up() {
    for verdict in [
        "YES to collect (held)",
        "CONTENT YES, NOT YET",
        "YES to TAG v0.1.0",
        "NOT YET",
    ] {
        assert!(
            candidates(&row("fs-x", A, verdict, "1")).is_empty(),
            "{verdict}"
        );
    }
}

#[test]
fn the_advisors_are_counted_per_exact_sha_and_a_later_no_takes_a_yes_away() {
    let yes = "YES to land ff at exactly this head";
    let text = row("fs-x", A, yes, "1") + &row("fs-x", A, yes, "2");
    assert_eq!(candidates(&text)[0].advisors.len(), 2);
    let text = row("fs-x", A, yes, "1") + &row("fs-x", A, yes, "1");
    assert_eq!(
        candidates(&text)[0].advisors.len(),
        1,
        "one advisor twice is one row"
    );
    let text = row("fs-x", A, yes, "1")
        + &row("fs-x", A, yes, "2")
        + &row("fs-x", A, "NO, withdrawn", "2");
    assert_eq!(candidates(&text)[0].advisors.len(), 1);
    let text = row("fs-x", A, yes, "1") + &row("fs-x", B, yes, "2");
    assert_eq!(
        candidates(&text)[0].advisors.len(),
        1,
        "a row on another sha counts for nobody here"
    );
}

#[test]
fn only_the_plain_agreed_form_is_unconditional() {
    for plain in [
        "YES to land ff at exactly this head",
        "YES to land ff at exactly this head on green branch CI",
        "YES to land ff at exactly this head on green CI (security class)",
        "YES to land ff at exactly this head on green branch CI, no tag (security class; A4 row too)",
        "yes to land ff at exactly this head on green CI, no tag",
    ] {
        assert!(plain_landing(plain), "{plain}");
    }
    for phrased in [
        "YES to land ff at exactly this head after 307b57b0 is landed",
        "YES to land ff at exactly this head with or after the door",
        "YES to land ff at exactly this head in its stack order",
        "YES to land ff at exactly this head in C7's lane",
        "YES to land ff at exactly this head under the landing condition of my 9611",
        "YES to land ff at exactly this head under the terms of 9611",
        "YES to land ff at exactly this head, same terms as my 9611",
        "YES to land ff at exactly this head on green CI (security class; lands only after the door)",
        "YES to land ff at exactly this head on green CI (A4 row follows)",
        "YES to land ff at exactly this head (held)",
        "YES to land ff once the door is released",
        "YES to land ff",
        "YES to land ff at exactly this head on green CI and later",
        "YES to collect",
        "",
    ] {
        assert!(!plain_landing(phrased), "{phrased}");
    }
}

fn with_note(verdict: &str, note: &str) -> String {
    format!("| fs-x | {A} (c9/x in /srv/work/x, local; 2 commits on {BASE}) | {verdict} | [by Advisor1] {note} |\n")
}

#[test]
fn a_condition_in_the_notes_cell_is_named_and_a_plain_note_is_not_one() {
    let yes = "YES to land ff at exactly this head on green CI";
    assert_eq!(
        candidates(&with_note(yes, "read the diff, fine"))[0].conditions,
        Vec::<String>::new()
    );
    for note in [
        "CONDITION: after the door",
        "the land row follows",
        "held until R3",
        "lands only after the connector",
    ] {
        assert_eq!(
            candidates(&with_note(yes, note))[0].conditions.len(),
            1,
            "{note}"
        );
    }
}

#[test]
fn a_phrased_verdict_is_a_condition_for_a_person() {
    let text = row(
        "fs-x",
        A,
        "YES to land ff at exactly this head once the door is released",
        "1",
    );
    assert_eq!(candidates(&text)[0].conditions.len(), 1);
}

#[test]
fn a_standing_not_yet_of_another_advisor_on_the_same_sha_refuses_the_head() {
    let yes = "YES to land ff at exactly this head";
    let text = row("fs-x", A, yes, "3") + &row("fs-x", A, "NOT YET, one must", "4");
    assert!(candidates(&text)[0].refused_by.contains("4"));
    let text = row("fs-x", A, yes, "3")
        + &row("fs-x", A, "NOT YET, one must", "4")
        + &row("fs-x", A, yes, "4");
    assert!(
        candidates(&text)[0].refused_by.is_empty(),
        "a later YES of the same advisor replaces the refusal"
    );
    let text = row("fs-x", A, yes, "3") + &row("fs-x", B, "NOT YET", "4");
    assert!(
        candidates(&text)[0].refused_by.is_empty(),
        "a refusal of another sha does not count"
    );
    let text = row("fs-x", A, "CONTENT YES, NOT YET (design)", "2") + &row("fs-x", A, yes, "1");
    assert!(
        candidates(&text)[0].refused_by.contains("2"),
        "a content-only YES with NOT YET refuses"
    );
}

#[test]
fn every_repo_has_its_own_newest_head() {
    let yes = "YES to land ff at exactly this head";
    let text = row("fs-x", A, yes, "1") + &row("fs-y", B, yes, "1");
    assert_eq!(
        candidates(&text)
            .iter()
            .map(|c| c.repo.as_str())
            .collect::<Vec<_>>(),
        ["fs-x", "fs-y"]
    );
}

#[test]
fn only_a_later_plain_landing_yes_of_the_same_advisor_takes_a_refusal_away() {
    let yes = "YES to land ff at exactly this head";
    let base = row("fs-x", A, yes, "3") + &row("fs-x", A, "NOT YET, one must", "4");
    for later in [
        "YES to collect (held)",
        "CONTENT YES, NOT YET",
        "YES to TAG v0.1.0",
        "YES to land ff once the door is released",
    ] {
        let text = base.clone() + &row("fs-x", A, later, "4");
        assert!(candidates(&text)[0].refused_by.contains("4"), "{later}");
    }
    let text = base + &row("fs-x", A, yes, "4");
    assert!(candidates(&text)[0].refused_by.is_empty());
}
