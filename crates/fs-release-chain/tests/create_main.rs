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
