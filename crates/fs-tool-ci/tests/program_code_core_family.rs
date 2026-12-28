//! Pattern: Arrange-Act-Assert (the family words `core-` and `engine-`: the repos of the new kernel, fs-core-<part> and fs-engine-<kind>, are Rust libraries, never read as programs).

use fs_tool_ci::program_code::Families;

const CORE_REPOS: [&str; 10] = [
    "fs-core-registry",
    "fs-core-object",
    "fs-core-format",
    "fs-core-engine",
    "fs-core-connector",
    "fs-core-door",
    "fs-core-module",
    "fs-core-starter",
    "fs-core-compositor",
    "fs-core-component",
];

const ENGINE_REPOS: [&str; 2] = ["fs-engine-blinc", "fs-engine-bevy"];

#[test]
fn the_new_family_words_are_listed_with_their_cut_and_two_advisors() {
    let e = Families::embedded();
    for (word, cut) in [
        ("core-", "ARCH-core-one-page"),
        ("engine-", "ARCH-core-one-page"),
    ] {
        let row = e
            .family
            .iter()
            .find(|f| f.word == word)
            .unwrap_or_else(|| panic!("{word} is a family word"));
        assert!(row.cut.contains(cut), "{word}");
        assert!(
            fs_tool_ci::program_code::names_two_advisors(&row.row),
            "{word}"
        );
    }
}

#[test]
fn every_new_repo_and_crate_carries_a_family_word_and_keyword() {
    let e = Families::embedded();
    let words = e.words();
    let keywords = e.keywords();
    for name in CORE_REPOS.iter().chain(&ENGINE_REPOS) {
        assert!(
            words.iter().any(|w| name.starts_with(&format!("fs-{w}"))),
            "{name}: no family word"
        );
        assert!(
            keywords.iter().any(|k| name.starts_with(k.as_str())),
            "{name}: no crate keyword"
        );
    }
}

#[test]
fn a_bare_name_of_the_new_stock_is_no_family_member() {
    let e = Families::embedded();
    let words = e.words();
    // no new family word for them: the compositor is fs-core-compositor and the blocks are fs-core-component (ruling of A1, 26.12.), both under `core-`
    for name in ["fs-compositor", "fs-blocks"] {
        assert!(
            !words.iter().any(|w| name.starts_with(&format!("fs-{w}"))),
            "{name}"
        );
    }
}

mod pcode;

/// The gate `program-code` on a repo checkout: the repo name is what decides (a bare name is a program and may hold no code).
fn run_repo(name: &str) -> (Vec<String>, String) {
    use pcode::{list, run, tree};
    let d = tree(&[
        ("src/lib.rs", "pub fn f() {}\n"),
        ("Cargo.toml", "[package]\nname = \"x\"\n"),
        ("README.md", "# x\n"),
    ]);
    run(d.path(), 4242, &format!("FreeSynergy-Net/{name}"), &list())
}

#[test]
fn a_core_or_engine_repo_with_rust_code_is_no_program_and_not_red_for_its_code() {
    for name in [
        "fs-core-object",
        "fs-core-registry",
        "fs-core-component",
        "fs-engine-blinc",
    ] {
        let (red, line) = run_repo(name);
        assert!(
            !red.iter().any(|m| m.starts_with("src/lib.rs:")),
            "{name}: its Rust file is red as if it were a program: {red:?} {line}"
        );
    }
}

#[test]
fn a_bare_name_without_a_family_word_stays_a_program_and_its_rust_file_is_red() {
    // `fs-compositor` is a listed bare code repo (data/name-families.toml `[[bare]]`, exactly that name); a name that only starts with it is a program again.
    let (red, _) = run_repo("fs-compositorx");
    assert!(red.iter().any(|m| m.starts_with("src/lib.rs:")), "{red:?}");
    let (listed, _) = run_repo("fs-compositor");
    assert!(
        !listed.iter().any(|m| m.starts_with("src/lib.rs:")),
        "{listed:?}"
    );
}
