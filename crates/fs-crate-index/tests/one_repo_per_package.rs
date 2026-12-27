//! One package belongs to one repo at a time: two open lines (no `until=`) of different repos naming the same package are refused; with `until=` on the old line
//! the file is fine (the case of fs-kernel-objects 0.7.0 and fs-core-object 0.9.0, both naming fs-object and fs-objects).

use fs_crate_index::allow::parse_allow;

const OLD_OPEN: &str = "o/fs-kernel-objects 0.7.0 fs-object fs-objects\n";
const NEW: &str = "o/fs-core-object 0.9.0 fs-object fs-objects\n";

#[test]
fn two_open_lines_of_two_repos_naming_one_package_are_refused() {
    let err = parse_allow(&format!("{OLD_OPEN}{NEW}"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("fs-object"), "{err}");
    assert!(err.contains("until="), "{err}");
}

#[test]
fn the_order_of_the_two_lines_does_not_matter() {
    assert!(parse_allow(&format!("{NEW}{OLD_OPEN}")).is_err());
}

#[test]
fn an_until_on_the_old_line_below_the_new_first_version_is_green() {
    let text = format!("o/fs-kernel-objects 0.7.0 until=0.8.0 fs-object fs-objects\n{NEW}");
    assert_eq!(parse_allow(&text).unwrap().len(), 2);
}

#[test]
fn an_until_that_still_overlaps_is_refused() {
    let text = format!("o/fs-kernel-objects 0.7.0 until=0.9.0 fs-object fs-objects\n{NEW}");
    assert!(parse_allow(&text).is_err());
}

#[test]
fn the_same_repo_may_repeat_a_package_and_other_packages_do_not_clash() {
    assert!(parse_allow("o/r 0.1.0 a\no/r 0.2.0 a b\n").is_ok());
    assert!(parse_allow("o/x 0.1.0 a\no/y 0.1.0 b\n").is_ok());
}

#[test]
fn another_spelling_of_the_same_index_name_is_the_same_package() {
    let old = "o/fs-kernel-objects 0.7.0 fs-objects\n";
    assert!(parse_allow(&format!("{old}o/fs-core-object 0.9.0 fs_objects\n")).is_err());
    assert!(parse_allow(&format!("o/fs-core-object 0.9.0 fs_objects\n{old}")).is_err());
}

#[test]
fn an_upper_case_package_name_is_refused_at_parse() {
    assert!(parse_allow("o/r 0.1.0 FS-objects\n").is_err());
    assert!(parse_allow("o/r 0.1.0 fs_objects\n").is_ok());
}
