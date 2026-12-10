//! Pattern: none (integration test): a `dead-tag` line in the scan - the tag is absent for it, used loudly, exact pair only, and a stale line stops the run.

mod support;

use std::fs;

use fs_crate_index::scan::ScanReport;
use fs_crate_index::{apply, scan};
use support::{ok, run, World};

const DEAD: &str = "dead-tag owner/demo v0.0.8 never entered the registry\n";

/// Tags v0.0.7 and v0.0.9 normally; v0.0.8 is a LIGHTWEIGHT tag, which the scan refuses (the run stops there).
fn world() -> World {
    let w = World::new();
    w.release("0.0.7", 1);
    w.write_crates("0.0.8", 2);
    w.commit("release 0.0.8");
    ok(&run(&w.src, "git", &["tag", "v0.0.8"], &[]));
    w.release("0.0.9", 3);
    w
}

fn go(w: &mut World, allow: &str) -> (ScanReport, String) {
    fs::write(&w.allow, allow).unwrap();
    let s = w.scan_args();
    let r = scan(&s).unwrap();
    let plan = fs::read_to_string(s.out.join("plan.txt")).unwrap();
    (r, plan)
}

const LINE: &str = "owner/demo 0.0.7 demo-base demo-lib demo-app\n";

#[test]
fn without_the_line_the_broken_tag_stops_the_run() {
    let mut w = world();
    let (r, _) = go(&mut w, LINE);
    assert!(r.error.as_deref().unwrap().contains("v0.0.8"), "{r:?}");
    assert_eq!(r.dead_tags_used, 0);
}

#[test]
fn with_the_line_the_tag_is_absent_and_the_use_is_logged_and_counted() {
    let mut w = world();
    let (r, plan) = go(&mut w, &format!("{LINE}{DEAD}"));
    assert!(r.error.is_none(), "{r:?}");
    assert_eq!(r.dead_tags_used, 1);
    assert!(
        r.notes
            .iter()
            .any(|n| n == "dead-tag: owner/demo v0.0.8 skipped (never entered the registry)"),
        "{:?}",
        r.notes
    );
    assert_eq!(r.entries, 6);
    assert!(plan.contains("v0.0.7") && plan.contains("v0.0.9") && !plan.contains("v0.0.8"));
}

#[test]
fn the_line_applies_to_the_exact_pair_only() {
    let mut w = world();
    // another tag of the same repo (present, fine): v0.0.8 is NOT skipped
    let (r, _) = go(
        &mut w,
        &format!("{LINE}dead-tag owner/demo v0.0.9 never entered the registry\n"),
    );
    assert!(r.error.as_deref().unwrap().contains("v0.0.8"), "{r:?}");
    assert_eq!(r.dead_tags_used, 1);
}

#[test]
fn the_same_tag_of_another_repo_does_not_skip_it() {
    let mut w = world();
    std::os::unix::fs::symlink(&w.src, w.root.join("owner/other.git")).unwrap();
    let text = format!(
        "{LINE}owner/other 0.0.7 demo-lib\ndead-tag owner/other v0.0.8 same tag, other repo\n"
    );
    let (r, _) = go(&mut w, &text);
    // the line of `owner/other` removes v0.0.8 there only; `owner/demo` still stops at it
    assert!(
        r.error.as_deref().unwrap().contains("owner/demo v0.0.8"),
        "{r:?}"
    );
}

#[test]
fn a_tag_that_is_in_the_registry_makes_the_line_stale_and_stops_the_run() {
    let mut w = World::new();
    w.release("0.0.7", 1);
    let s = w.scan_args();
    let r = scan(&s).unwrap();
    assert!(r.error.is_none() && r.entries == 3, "{r:?}");
    apply(&w.apply_args(&s)).unwrap();
    let (r, plan) = go(
        &mut w,
        &format!("{LINE}dead-tag owner/demo v0.0.7 never entered the registry\n"),
    );
    assert!(
        r.error.as_deref().unwrap().contains("IS in the registry"),
        "{r:?}"
    );
    assert_eq!(r.dead_tags_used, 0);
    assert!(plan.is_empty());
}

#[test]
fn a_tag_that_is_gone_or_below_the_first_version_makes_the_line_stale() {
    let mut w = world();
    for (line, why) in [
        (
            "dead-tag owner/demo v0.0.99 never entered the registry\n",
            "not in the repo",
        ),
        (
            "dead-tag owner/demo v0.0.7 never entered the registry\n",
            "below the first version",
        ),
    ] {
        let allow = format!("owner/demo 0.0.8 demo-base demo-lib demo-app\n{line}");
        let (r, _) = go(&mut w, &allow);
        assert!(r.error.as_deref().unwrap().contains(why), "{why}: {r:?}");
    }
}
