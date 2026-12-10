//! Pattern: none (test: the `semver-skip` line of the allow file; valid forms and every malformed form = the whole file is refused).

use fs_crate_index::{parse_allow, parse_allow_file, CheckedIn};

const SRC: &str = "o/r 0.1.0 pkg-a pkg-b\n";
const OK: &str =
    "semver-skip pkg-a xcap checked-in=o/r/check/semver-all because capture needs wayland\n";

#[test]
fn a_valid_line_becomes_objects_and_stands_anywhere() {
    for text in [format!("{SRC}{OK}"), format!("{OK}{SRC}")] {
        let a = parse_allow_file(&text).unwrap();
        assert_eq!(a.sources.len(), 1);
        let s = &a.skips[0];
        assert_eq!((s.package.as_str(), s.feature.as_str()), ("pkg-a", "xcap"));
        assert_eq!(
            s.checked_in,
            CheckedIn::parse("o/r/check/semver-all").unwrap()
        );
        assert_eq!(s.reason.to_string(), "because capture needs wayland");
    }
}

#[test]
fn the_publisher_side_parser_still_returns_only_sources() {
    assert_eq!(parse_allow(&format!("{SRC}{OK}")).unwrap().len(), 1);
}

#[test]
fn every_malformed_line_refuses_the_whole_file() {
    let bad = [
        "semver-skip pkg-a xcap because capture needs wayland",
        "semver-skip pkg-a xcap checked-in=o/r/check/job",
        "semver-skip pkg-a xcap checked-in=o/r/check/job two words",
        "semver-skip pkg-a xcap checked-in=o/r/check three words here",
        "semver-skip pkg-a xcap checked-in=o/r/check/job/extra three words here",
        "semver-skip pkg-a",
        "semver-skip pkg-a x/y checked-in=o/r/check/job three words here",
        "semver-skip pkg-a xcap checked-in=o/r/check/job three words here\nsemver-skip pkg-a xcap checked-in=o/r/check/other three words here",
        "semver-skip pkg-zzz xcap checked-in=o/r/check/job three words here",
    ];
    for line in bad {
        let e = parse_allow_file(&format!("{SRC}{line}\n"));
        assert!(e.is_err(), "must be refused: {line}");
        assert!(parse_allow(&format!("{SRC}{line}\n")).is_err(), "{line}");
    }
}

#[test]
fn one_line_per_feature_two_features_are_fine() {
    let two =
        format!("{SRC}{OK}semver-skip pkg-a other checked-in=o/r/check/job three words here\n");
    assert_eq!(parse_allow_file(&two).unwrap().skips.len(), 2);
}
