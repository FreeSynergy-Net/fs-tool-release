//! The family-word key: a new word needs a cut and a row naming two advisors, and keeps the floors.

mod pcode;

use fs_release::program_code::{families_ratchet, names_two_advisors, Families};

const BASE: &str =
    "[[family]]\nword = \"format-\"\ncut = \"CUT-x\"\nrow = \"Advisor1+Advisor2 row\"\n";

fn run(new: &str) -> Vec<String> {
    families_ratchet(
        &Families::parse(BASE).unwrap(),
        &Families::parse(new).unwrap(),
        &pcode::list(),
    )
}

#[test]
fn unchanged_list_is_clean() {
    assert_eq!(run(BASE), Vec::<String>::new());
}

#[test]
fn new_word_without_row_is_refused() {
    let new = format!("{BASE}[[family]]\nword = \"zip-\"\ncut = \"CUT-y\"\n");
    assert!(run(&new)
        .iter()
        .any(|r| r.contains("zip-") && r.contains("row")));
}

#[test]
fn new_word_with_one_advisor_is_refused() {
    let new = format!("{BASE}[[family]]\nword = \"zip-\"\ncut = \"CUT-y\"\nrow = \"Advisor1 only, Advisor1 again\"\n");
    assert_ne!(run(&new), Vec::<String>::new());
}

#[test]
fn new_word_with_cut_and_two_advisors_is_accepted() {
    let new = format!(
        "{BASE}[[family]]\nword = \"zip-\"\ncut = \"CUT-y\"\nrow = \"Advisor3+Advisor1 22.12.\"\n"
    );
    assert_eq!(run(&new), Vec::<String>::new());
}

#[test]
fn floors_hold_whatever_the_row_says() {
    for w in ["", "-", "fs-", "fs-x-", "nodash", "old"] {
        let new =
            format!("{BASE}[[family]]\nword = \"{w}\"\ncut = \"c\"\nrow = \"Advisor1+Advisor2\"\n");
        assert_ne!(
            run(&new),
            Vec::<String>::new(),
            "word {w:?} must be refused"
        );
    }
}

#[test]
fn two_advisors_are_counted_by_number() {
    assert!(names_two_advisors("Advisor3+Advisor1"));
    assert!(!names_two_advisors("Advisor3 Advisor3"));
    assert!(!names_two_advisors("Advisor"));
}

#[test]
fn embedded_list_is_valid_and_clean() {
    let e = Families::embedded();
    assert_ne!(e.family.len(), 0);
    assert_eq!(
        families_ratchet(&Families::default(), &e, &pcode::list()),
        Vec::<String>::new()
    );
}
