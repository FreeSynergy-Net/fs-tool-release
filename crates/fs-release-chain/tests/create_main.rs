//! Pattern: Arrange-Act-Assert (the rows that may create the FIRST main of a repo: two different advisors, each a YES that says "create main" at exactly the head).

use fs_release_chain::approval::create_main::{advisors, allowed};
use fs_release_chain::approval::rows::table;

const HEAD: &str = "36afeebd0000000000000000000000000000abcd";

fn rows(text: &str) -> Vec<fs_release_chain::approval::rows::Row> {
    table(text)
}

#[test]
fn two_different_advisors_saying_create_main_at_the_exact_head_allow_it() {
    let t = format!(
        "| fs-module-maker first landing (advisor 3) | {HEAD} | YES to create main at exactly this sha |\n| fs-module-maker first landing (advisor 4) | {HEAD} | YES to create main at exactly this sha |\n"
    );
    assert!(allowed(&rows(&t), "fs-module-maker", HEAD));
}

#[test]
fn one_advisor_twice_a_plain_land_row_or_another_head_or_repo_do_not() {
    let one = format!("| fs-module-maker (advisor 3) | {HEAD} | YES to create main at exactly this sha |\n| fs-module-maker (advisor 3, again) | {HEAD} | YES to create main |\n");
    assert!(
        !allowed(&rows(&one), "fs-module-maker", HEAD),
        "one advisor is too thin"
    );
    let plain = format!("| fs-module-maker (advisor 3) | {HEAD} | YES land ff, no tag |\n| fs-module-maker (advisor 4) | {HEAD} | YES land ff |\n");
    assert!(
        advisors(&rows(&plain), "fs-module-maker", HEAD).is_empty(),
        "a land row never creates main"
    );
    let other = format!("| fs-module-model (advisor 3) | {HEAD} | YES to create main |\n| fs-module-model (advisor 4) | {HEAD} | YES to create main |\n");
    assert!(
        !allowed(&rows(&other), "fs-module-maker", HEAD),
        "another repo"
    );
    let wrong = "| fs-module-maker (advisor 3) | 21e19444000000000000000000000000000000aa | YES to create main |\n| fs-module-maker (advisor 4) | 21e19444000000000000000000000000000000aa | YES to create main |\n";
    assert!(
        !allowed(&rows(wrong), "fs-module-maker", HEAD),
        "another head"
    );
    let no = format!("| fs-module-maker (advisor 3) | {HEAD} | NO, do not create main |\n| fs-module-maker (advisor 4) | {HEAD} | YES to create main |\n");
    assert!(!allowed(&rows(&no), "fs-module-maker", HEAD));
}

#[test]
fn the_advisor_marker_in_the_verdict_cell_counts_like_the_one_in_the_subject() {
    let t = format!(
        "| fs-module-maker first landing | {HEAD} | YES to create main at exactly this sha. Advisor 3 row |\n| fs-module-maker first landing | {HEAD} | YES to create main at exactly this sha. Advisor 4 row |\n"
    );
    assert!(allowed(&rows(&t), "fs-module-maker", HEAD));
}

#[test]
fn a_row_that_names_two_advisors_counts_for_nobody() {
    let t = format!(
        "| fs-module-maker (advisor 4) | {HEAD} | YES to create main |\n| fs-module-maker | {HEAD} | YES to create main. Advisor 1 row, replaces advisor 4's row |\n"
    );
    assert!(
        !allowed(&rows(&t), "fs-module-maker", HEAD),
        "one advisor with a row that also names another one must not pass as two"
    );
    let ambiguous = format!(
        "| fs-module-maker (advisor 3) | {HEAD} | YES to create main |\n| fs-module-maker (advisor 3 and advisor 4) | {HEAD} | YES to create main |\n"
    );
    assert!(!allowed(&rows(&ambiguous), "fs-module-maker", HEAD));
}

#[test]
fn a_later_refusal_or_withdrawal_of_the_same_advisor_cancels_the_row() {
    let t = format!(
        "| fs-module-maker (advisor 3) | {HEAD} | YES to create main |\n| fs-module-maker (advisor 4) | {HEAD} | YES to create main |\n| fs-module-maker (advisor 4) | {HEAD} | NOT YET, withdrawn |\n"
    );
    assert!(!allowed(&rows(&t), "fs-module-maker", HEAD));
    let again = format!("{t}| fs-module-maker (advisor 4) | {HEAD} | YES to create main |\n");
    assert!(
        allowed(&rows(&again), "fs-module-maker", HEAD),
        "the LAST row per advisor decides"
    );
}

#[test]
fn only_a_verdict_cell_that_starts_with_yes_to_create_main_counts() {
    let t = format!(
        "| fs-module-maker (advisor 3) | {HEAD} | YES to create main at exactly this sha |\n| fs-module-maker (advisor 4) | {HEAD} | YES to land ff; do not create main |\n"
    );
    assert!(
        !allowed(&rows(&t), "fs-module-maker", HEAD),
        "the phrase somewhere inside a land row is no create-main row"
    );
}
