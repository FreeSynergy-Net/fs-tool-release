//! Pattern: Arrange-Act-Assert (the family word `object-`: the value-kind repos fs-object-<kind> are Rust libraries, never read as programs).

use fs_tool_ci::program_code::Families;

const KIND_REPOS: [&str; 13] = [
    "fs-object-decimal-number",
    "fs-object-currency-code",
    "fs-object-time-zone",
    "fs-object-language-tag",
    "fs-object-media-type",
    "fs-object-gtin",
    "fs-object-geo-point",
    "fs-object-date",
    "fs-object-date-time",
    "fs-object-color",
    "fs-object-quantity",
    "fs-object-email-address",
    "fs-object-phone-number",
];

#[test]
fn the_object_family_word_is_listed_with_its_cut_and_two_advisors() {
    let e = Families::embedded();
    let row = e
        .family
        .iter()
        .find(|f| f.word == "object-")
        .expect("object- is a family word");
    assert!(row.cut.contains("PAPER-object-contract"));
    assert!(fs_tool_ci::program_code::names_two_advisors(&row.row));
}

#[test]
fn every_kind_repo_and_crate_carries_a_family_word_and_keyword() {
    let e = Families::embedded();
    let words = e.words();
    let keywords = e.keywords();
    for name in KIND_REPOS {
        assert!(
            words.iter().any(|w| name.starts_with(&format!("fs-{w}"))),
            "{name} has no family word, the program-code gate would read it as a program"
        );
        assert!(
            keywords.iter().any(|k| name.starts_with(k.as_str())),
            "{name} carries no crate-name keyword"
        );
    }
}
