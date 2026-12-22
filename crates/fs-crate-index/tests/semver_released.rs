//! Pattern: none (integration test: the semver gate when the registry already holds the version of the head).

mod support;

use std::fs;

use fs_crate_index::{apply, gate, scan, Outcome, SemverArgs};
use support::{ok, run, World};

/// The survey case: the registry already holds the head's version (0.0.7): that release is its own baseline, never the predecessor.
#[test]
fn a_released_version_of_the_head_is_its_own_baseline() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    assert_eq!(scan(&s).unwrap().entries, 3);
    apply(&w.apply_args(&s)).unwrap();
    let bin = w.root.join("fake-semver.sh");
    let log = w.root.join("semver-args.txt");
    fs::write(
        &bin,
        format!("#!/bin/sh\necho \"$@\" >> {}\nexit 0\n", log.display()),
    )
    .unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    let a = SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: "demo-base".into(),
        source: w.src.clone(),
        version: Some("0.0.7".parse().unwrap()),
        semver_checks: Some(bin),
        work_dir: w.root.join("semver-work"),
    };
    assert_eq!(
        gate(&a).unwrap(),
        Outcome::Compared("0.0.7".parse().unwrap())
    );
    assert!(fs::read_to_string(&log)
        .unwrap()
        .contains("baseline-demo-base-0.0.7/demo-base-0.0.7"));
}
