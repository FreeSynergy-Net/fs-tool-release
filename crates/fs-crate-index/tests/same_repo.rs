//! Pattern: none (integration test): several lines of the allow list for ONE repo (`scan`: one clone per repo+tag, a lower bound per package), and a line without tag is said, not green.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_crate_index::allow::parse_allow;
use fs_crate_index::plan::fold;
use fs_crate_index::scan;
use semver::Version;
use support::World;

fn allow(w: &World, text: &str) {
    fs::write(&w.allow, text).unwrap();
}

fn rows(plan: &str) -> Vec<(String, String)> {
    let mut r: Vec<(String, String)> = plan
        .lines()
        .map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c[1].to_string(), c[4].to_string())
        })
        .collect();
    r.sort();
    r
}

#[test]
fn two_lines_of_one_repo_share_one_clone_per_tag_and_each_package_has_its_own_lower_bound() {
    let mut w = World::new();
    w.release("0.0.7", 1);
    w.release("0.0.8", 2);
    allow(
        &w,
        "owner/demo 0.0.7 demo-base demo-lib\nowner/demo 0.0.8 demo-app\n",
    );
    let s = w.scan_args();
    let rep = scan(&s).unwrap();
    assert!(rep.error.is_none(), "{rep:?}");
    let plan = fs::read_to_string(s.out.join("plan.txt")).unwrap();
    let want: Vec<(String, String)> = [
        ("v0.0.7", "demo-base"),
        ("v0.0.7", "demo-lib"),
        ("v0.0.8", "demo-app"),
        ("v0.0.8", "demo-base"),
        ("v0.0.8", "demo-lib"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    // demo-app only from 0.0.8, never from tag v0.0.7
    assert_eq!(rows(&plan), want);
    // ONE clone per repo+tag
    let clones: Vec<String> = fs::read_dir(&s.work_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with("target-") && n.starts_with("owner_demo-"))
        .collect();
    assert_eq!(clones.len(), 2, "{clones:?}");
}

#[test]
fn the_order_of_the_lines_does_not_change_the_plan() {
    let a = parse_allow("o/r 0.4.0 x y\no/r 0.4.1 z\n").unwrap();
    let b = parse_allow("o/r 0.4.1 z\no/r 0.4.0 x y\n").unwrap();
    assert_eq!(fold(&a), fold(&b));
    let p = &fold(&a)[0];
    assert_eq!(p.packages_at(&Version::new(0, 4, 0)), ["x", "y"]);
    assert_eq!(p.packages_at(&Version::new(0, 4, 1)), ["x", "y", "z"]);
}

#[test]
fn a_line_without_a_tag_is_reported_as_not_checked() {
    let mut w = World::new();
    w.release("0.0.7", 1);
    allow(
        &w,
        "owner/demo 0.0.7 demo-base demo-lib demo-app\nowner/demo 0.0.9 demo-app\n",
    );
    let rep = scan(&w.scan_args()).unwrap();
    assert!(rep.error.is_none(), "{rep:?}");
    assert!(
        rep.notes
            .iter()
            .any(|n| n == "NOT CHECKED: owner/demo 0.0.9: kein Tag"),
        "{:?}",
        rep.notes
    );
    assert_eq!(rep.entries, 3);
}

#[test]
fn the_file_order_of_the_repos_is_kept_not_sorted() {
    let a =
        parse_allow("o/zeta 0.1.0 z\no/alpha 0.1.0 a\no/zeta 0.2.0 z2\no/mid 0.1.0 m\n").unwrap();
    let names: Vec<String> = fold(&a).into_iter().map(|p| p.repo).collect();
    assert_eq!(names, ["o/zeta", "o/alpha", "o/mid"]);
}
