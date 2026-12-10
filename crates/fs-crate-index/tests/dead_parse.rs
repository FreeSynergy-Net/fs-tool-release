//! Pattern: none (test: the `dead-tag` line of the allow file; the valid form and every malformed form = the whole file is refused).

use fs_crate_index::{parse_allow, parse_allow_file, DeadTag};

const SRC: &str = "o/r 0.1.0 pkg-a\no/s 0.1.0 pkg-b\n";
const OK: &str = "dead-tag o/r v0.6.2 never entered the registry\n";

#[test]
fn a_valid_line_becomes_an_object_and_stands_anywhere() {
    for text in [format!("{SRC}{OK}"), format!("{OK}{SRC}")] {
        let a = parse_allow_file(&text).unwrap();
        assert_eq!(a.sources.len(), 2);
        let d = &a.dead[0];
        assert_eq!((d.repo.as_str(), d.tag().as_str()), ("o/r", "v0.6.2"));
        assert_eq!(d.reason.to_string(), "never entered the registry");
        assert_eq!(
            d.notice(),
            "dead-tag: o/r v0.6.2 skipped (never entered the registry)"
        );
    }
}

#[test]
fn the_publisher_side_parser_still_returns_only_sources_and_checks_the_line() {
    assert_eq!(parse_allow(&format!("{SRC}{OK}")).unwrap().len(), 2);
    assert!(parse_allow(&format!("{SRC}dead-tag o/r v1 x y z\n")).is_err());
}

#[test]
fn every_malformed_line_refuses_the_whole_file() {
    let bad = [
        "dead-tag",
        "dead-tag o/r",
        "dead-tag o/r v0.6.2",
        "dead-tag o/r v0.6.2 two words",
        "dead-tag o/r 0.6.2 never entered here",
        "dead-tag o/r v0.6 never entered here",
        "dead-tag o/r v0.6.* never entered here",
        "dead-tag o/r v* never entered here",
        "dead-tag o/r v0.6.2-rc.1 never entered here",
        "dead-tag o/r v0.6.2+build never entered here",
        "dead-tag o/r v0.06.2 never entered here",
        "dead-tag o/r refs/tags/v0.6.2 never entered here",
        "dead-tag o never entered here v0.6.2",
        "dead-tag o/* v0.6.2 never entered here",
        "dead-tag o/r/x v0.6.2 never entered here",
        "dead-tag zzz/unknown v0.6.2 never entered here",
        "dead-tag o/r v0.6.2 never entered here\ndead-tag o/r v0.6.2 listed twice here",
    ];
    for line in bad {
        let text = format!("{SRC}{line}\n");
        assert!(parse_allow_file(&text).is_err(), "must be refused: {line}");
        assert!(parse_allow(&text).is_err(), "{line}");
    }
}

#[test]
fn one_line_per_exact_pair_other_tags_and_repos_are_fine() {
    let text = format!(
        "{SRC}{OK}dead-tag o/r v0.6.3 another dead tag\ndead-tag o/s v0.6.2 same tag, other repo\n"
    );
    assert_eq!(parse_allow_file(&text).unwrap().dead.len(), 3);
}

#[test]
fn the_object_knows_its_exact_pair_only() {
    let d = DeadTag::parse(&["dead-tag", "o/r", "v0.6.2", "never", "entered", "here"]).unwrap();
    assert!(d.is("o/r", "v0.6.2"));
    assert!(!d.is("o/r", "v0.6.3") && !d.is("o/s", "v0.6.2") && !d.is("o/r", "v0.6.20"));
}
