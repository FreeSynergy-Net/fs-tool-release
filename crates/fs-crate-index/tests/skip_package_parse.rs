//! Pattern: none (test: the `semver-skip-package` line of the allow file; valid form and every malformed form = the whole file is refused).

use fs_crate_index::{parse_allow, parse_allow_file, CheckedIn};

const SRC: &str = "o/r 0.1.0 pkg-a pkg-b\n";
const OK: &str =
    "semver-skip-package pkg-a checked-in=o/r/check/probe because it is a generated pointer\n";

#[test]
fn a_valid_line_becomes_an_object_and_stands_anywhere() {
    for text in [format!("{SRC}{OK}"), format!("{OK}{SRC}")] {
        let a = parse_allow_file(&text).unwrap();
        let s = &a.package_skips[0];
        assert_eq!(s.package, "pkg-a");
        assert_eq!(s.checked_in, CheckedIn::parse("o/r/check/probe").unwrap());
        assert_eq!(s.reason.to_string(), "because it is a generated pointer");
        assert_eq!(a.skips.len(), 0);
    }
}

#[test]
fn the_publisher_side_parser_still_returns_only_sources() {
    assert_eq!(parse_allow(&format!("{SRC}{OK}")).unwrap().len(), 1);
}

#[test]
fn every_malformed_line_refuses_the_whole_file() {
    let bad = [
        "semver-skip-package pkg-a because it is generated",
        "semver-skip-package pkg-a checked-in=o/r/check/job",
        "semver-skip-package pkg-a checked-in=o/r/check/job two words",
        "semver-skip-package pkg-a checked-in=o/r/check three words here",
        "semver-skip-package pkg-a checked-in=o/r/check/job/extra three words here",
        "semver-skip-package",
        "semver-skip-package p/a checked-in=o/r/check/job three words here",
        "semver-skip-package pkg-zzz checked-in=o/r/check/job three words here",
        "semver-skip-package pkg-a checked-in=o/r/check/job three words here\nsemver-skip-package pkg-a checked-in=o/r/check/other three words here",
        "semver-skip pkg-a xcap checked-in=o/r/check/job three words here\nsemver-skip-package pkg-a checked-in=o/r/check/job three words here",
    ];
    for line in bad {
        assert!(
            parse_allow_file(&format!("{SRC}{line}\n")).is_err(),
            "must be refused: {line}"
        );
        assert!(parse_allow(&format!("{SRC}{line}\n")).is_err(), "{line}");
    }
}
