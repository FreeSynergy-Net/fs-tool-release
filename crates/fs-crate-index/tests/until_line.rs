//! The optional `until=X.Y.Z` of a source line: the packages of a line stop at that version, so the scan of an old tag never looks for a package a later tag
//! no longer has, and a later line may name the packages of the later tags.

use fs_crate_index::allow::parse_allow;
use fs_crate_index::plan::fold;
use semver::Version;

const LINES: &str = "o/r 0.8.1 until=0.16.1 old new\no/r 0.18.0 new other\n";

#[test]
fn a_line_stops_at_its_until_version_and_the_later_line_takes_over() {
    let plan = &fold(&parse_allow(LINES).unwrap())[0];
    assert_eq!(plan.packages_at(&Version::new(0, 16, 1)), ["old", "new"]);
    assert_eq!(
        plan.packages_at(&Version::new(0, 17, 0)),
        Vec::<String>::new()
    );
    assert_eq!(plan.packages_at(&Version::new(0, 18, 0)), ["new", "other"]);
}

#[test]
fn the_order_of_the_lines_does_not_change_the_plan_with_until() {
    let swapped = "o/r 0.18.0 new other\no/r 0.8.1 until=0.16.1 old new\n";
    assert_eq!(
        fold(&parse_allow(LINES).unwrap()),
        fold(&parse_allow(swapped).unwrap())
    );
}

#[test]
fn a_line_without_until_keeps_the_old_rule_the_first_line_wins() {
    let plan = &fold(&parse_allow("o/r 0.1.0 a\no/r 0.2.0 a b\n").unwrap())[0];
    assert_eq!(plan.packages_at(&Version::new(0, 2, 0)), ["a", "b"]);
}

#[test]
fn a_bad_until_refuses_the_whole_file() {
    assert!(parse_allow("o/r 0.2.0 until=0.1.0 a\n").is_err());
    assert!(parse_allow("o/r 0.2.0 until=x a\n").is_err());
    assert!(parse_allow("o/r 0.2.0 until=0.3.0\n").is_err());
}

#[test]
fn covers_judges_both_bounds_whatever_the_order_of_the_lines() {
    for text in [
        LINES,
        "o/r 0.18.0 new other\no/r 0.8.1 until=0.16.1 old new\n",
    ] {
        let lines = parse_allow(text).unwrap();
        let hit = |v: Version| lines.iter().filter(|l| l.covers(&v)).count();
        assert_eq!(hit(Version::new(0, 8, 0)), 0);
        assert_eq!(hit(Version::new(0, 16, 1)), 1);
        assert_eq!(hit(Version::new(0, 17, 0)), 0);
        assert_eq!(hit(Version::new(0, 18, 0)), 1);
    }
}
