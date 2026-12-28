//! The range cell `N commits on <base>` of a verdict row: the base is the first word that starts with a sha; branch words before it are skipped.

use fs_release_chain::approval::rows::Row;

const BASE: &str = "7be0e45ab724e53cff71fe129dd97b446efea36b";

fn base_of(sha_cell: &str) -> Option<(usize, String)> {
    let row = Row::parse(&format!(
        "| fs-tool-release | {sha_cell} | YES to land | [by Advisor1] x |"
    ))?;
    row.range().map(|(count, base)| (count, base.to_string()))
}

#[test]
fn r_01_the_plain_forms_read_the_base() {
    for words in ["", "main ", "origin/main "] {
        let cell = format!("{BASE} (unreviewed/x; 2 commits on {words}{BASE}: 1a2b3c4d 5e6f7a8b)");
        assert_eq!(
            base_of(&cell),
            Some((2, BASE.to_string())),
            "words: {words:?}"
        );
    }
}

#[test]
fn r_02_words_before_the_sha_are_skipped_and_never_read_as_the_base() {
    for words in ["tool main ", "fs-tool-release main ", "tool "] {
        let cell = format!("{BASE} (unreviewed/x; 1 commit on {words}{BASE})");
        assert_eq!(
            base_of(&cell),
            Some((1, BASE.to_string())),
            "words: {words:?}"
        );
    }
}

#[test]
fn r_03_a_cell_without_a_sha_after_on_has_no_range() {
    assert_eq!(
        base_of(&format!("{BASE} (unreviewed/x; 2 commits on main)")),
        None
    );
    assert_eq!(
        base_of(&format!(
            "{BASE} (unreviewed/x; 2 commits on tool main abc)"
        )),
        None
    );
}

#[test]
fn r_04_a_word_that_only_looks_like_hex_is_no_base() {
    // `defaced` and `deadbeef-x` are branch words, not shas: the real sha after them is the base.
    for words in ["defaced ", "deadbeef-x ", "defaced main "] {
        let cell = format!("{BASE} (unreviewed/x; 1 commit on {words}{BASE})");
        assert_eq!(
            base_of(&cell),
            Some((1, BASE.to_string())),
            "words: {words:?}"
        );
    }
    assert_eq!(
        base_of(&format!("{BASE} (unreviewed/x; 1 commit on defaced)")),
        None
    );
    // a 41-digit word is no sha either
    assert_eq!(
        base_of(&format!("{BASE} (unreviewed/x; 1 commit on {BASE}0)")),
        None
    );
}
