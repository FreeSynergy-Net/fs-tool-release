//! The bare code repo names: a new name needs a cut and a row naming two advisors and keeps its floors; a listed name is no program, only exactly that name.

mod pcode;

use fs_tool_ci::program_code::{families_ratchet, Families};

const BASE: &str =
    "[[bare]]\nname = \"engine\"\ncut = \"CUT-x\"\nrow = \"Advisor1+Advisor2 row\"\n";

fn run(new: &str) -> Vec<String> {
    families_ratchet(
        &Families::parse(BASE).unwrap(),
        &Families::parse(new).unwrap(),
        &pcode::list(),
    )
}

#[test]
fn b_01_an_unchanged_list_is_clean_and_the_names_are_read() {
    assert_eq!(run(BASE), Vec::<String>::new());
    assert_eq!(
        Families::parse(BASE).unwrap().bare_names(),
        vec!["engine".to_string()]
    );
}

#[test]
fn b_02_a_new_name_without_cut_or_with_one_advisor_is_refused() {
    let no_cut = format!("{BASE}[[bare]]\nname = \"zip\"\nrow = \"Advisor3+Advisor1 28.12.\"\n");
    assert!(run(&no_cut)
        .iter()
        .any(|r| r.contains("zip") && r.contains("cut")));
    let one = format!("{BASE}[[bare]]\nname = \"zip\"\ncut = \"CUT-y\"\nrow = \"Advisor1 only, Advisor1 again\"\n");
    assert!(run(&one)
        .iter()
        .any(|r| r.contains("zip") && r.contains("row")));
}

#[test]
fn b_03_a_new_name_with_cut_and_two_advisors_is_accepted() {
    let new = format!(
        "{BASE}[[bare]]\nname = \"zip\"\ncut = \"CUT-y\"\nrow = \"Advisor3+Advisor1 28.12.\"\n"
    );
    assert_eq!(run(&new), Vec::<String>::new());
}

#[test]
fn b_04_the_floors_refuse_a_prefix_a_hyphen_a_capital_and_an_empty_name() {
    for bad in ["fs-zip", "zip-x", "Zip", ""] {
        let new = format!("{BASE}[[bare]]\nname = \"{bad}\"\ncut = \"CUT-y\"\nrow = \"Advisor3+Advisor1 28.12.\"\n");
        assert!(run(&new).iter().any(|r| r.contains("one word")), "{bad:?}");
    }
}

#[test]
fn b_05_a_listed_bare_name_is_no_program_only_exactly_that_name() {
    use fs_tool_ci::program_code::check;
    let code = pcode::tree(&[
        ("src/lib.rs", "pub fn x() {}\n"),
        ("Cargo.toml", "[package]\nname = \"x\"\n"),
    ]);
    for name in ["fs-compositor", "fs-engine", "fs-operator", "fs-os"] {
        let (_, signals, line) = check(code.path(), pcode::ID, name, &pcode::list());
        assert!(signals.is_empty(), "{name}: {line}");
    }
    let (_, signals, _) = check(code.path(), pcode::ID, "fs-compositorx", &pcode::list());
    assert!(
        !signals.is_empty(),
        "a name that only starts with a bare name stays a program"
    );
    let (_, signals, _) = check(code.path(), pcode::ID, "fs-zip", &pcode::list());
    assert!(!signals.is_empty(), "an unlisted bare name stays a program");
}
