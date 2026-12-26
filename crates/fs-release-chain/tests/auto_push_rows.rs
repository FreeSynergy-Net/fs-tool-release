//! `auto-push`: which head a verdict file puts up, and how the rows of the advisors are counted. A row both ways for every rule.

use fs_release_chain::approval::rows::table;
use fs_release_chain::auto_push::{newest_per_repo, Candidate};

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
fn a_condition_in_words_is_named_and_a_plain_green_ci_is_not_one() {
    let text = row(
        "fs-x",
        A,
        "YES to land ff at exactly this head on green CI (security class)",
        "1",
    );
    assert_eq!(candidates(&text)[0].conditions, Vec::<String>::new());
    for verdict in [
        "YES to land ff once the door release is in the index",
        "YES to land ff (held)",
        "YES to land ff, lands only after the connector",
    ] {
        assert_eq!(
            candidates(&row("fs-x", A, verdict, "1"))[0]
                .conditions
                .len(),
            1,
            "{verdict}"
        );
    }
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
