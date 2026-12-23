//! Pattern: none (integration test: the semver gate when the registry already holds the version of the head).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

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
        strictly_lower: false,
        require_baseline: false,
    };
    assert_eq!(
        gate(&a).unwrap(),
        Outcome::Compared("0.0.7".parse().unwrap())
    );
    assert!(fs::read_to_string(&log)
        .unwrap()
        .contains("baseline-demo-base-0.0.7/demo-base-0.0.7"));
}

/// A run of the TAG of the version (`strictly_lower`): the release is never its own baseline (a tag run that compared the release with itself would always pass).
#[test]
fn a_tag_run_takes_a_strictly_lower_baseline() {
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
        strictly_lower: true,
        require_baseline: false,
    };
    // no lower version exists in this world: with the strict rule there is no baseline at all (never the release itself)
    assert_eq!(gate(&a).unwrap(), Outcome::NoBaseline);
    assert!(
        !log.exists(),
        "no semver-checks run against the release itself"
    );
}

fn fake(w: &support::World, name: &str, exit: u8) -> std::path::PathBuf {
    let bin = w.root.join(name);
    fs::write(&bin, format!("#!/bin/sh\nexit {exit}\n")).unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    bin
}

fn strict(w: &support::World, bin: std::path::PathBuf, n: u32, v: &str) -> SemverArgs {
    SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: "demo-base".into(),
        source: w.src.clone(),
        version: Some(v.parse().unwrap()),
        semver_checks: Some(bin),
        strictly_lower: true,
        require_baseline: false,
        work_dir: w.root.join(format!("semver-strict-{n}")),
    }
}

/// Release run on its own tag (`--strictly-lower`): the registry holds 0.0.7 and the version being released, 0.0.8. The baseline is 0.0.7, never 0.0.8 itself,
/// and a breaking change against it (semver-checks red) is RED. Kit row (c3 R1).
#[test]
fn a_release_run_compares_with_the_lower_version_and_a_break_is_red() {
    let mut w = World::new();
    w.release("0.0.7", 41);
    w.release("0.0.8", 42);
    let s = w.scan_args();
    assert!(scan(&s).unwrap().entries >= 3);
    apply(&w.apply_args(&s)).unwrap();
    let green = fake(&w, "g.sh", 0);
    // 0.0.7 -> 0.0.8 is a breaking step by the caret rule, also when 0.0.8 is already in the registry: the run is `major` against the LOWER baseline
    assert_eq!(
        gate(&strict(&w, green, 1, "0.0.8")).unwrap(),
        Outcome::BreakingStep("0.0.7".parse().unwrap(), "0.0.8".parse().unwrap())
    );
    let red = fake(&w, "r.sh", 1);
    let e = gate(&strict(&w, red, 2, "0.0.8")).unwrap_err();
    let t = format!("{e:#}");
    assert!(t.contains("semver gate RED") && t.contains("0.0.7"), "{t}");
}

/// The first release (nothing lower in the registry) passes with `no baseline`.
#[test]
fn a_first_release_has_no_baseline() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    scan(&s).unwrap();
    apply(&w.apply_args(&s)).unwrap();
    let bin = fake(&w, "g.sh", 1); // never called: no baseline
    assert_eq!(
        gate(&strict(&w, bin.clone(), 3, "0.0.7")).unwrap(),
        Outcome::NoBaseline
    );
}

/// `strictly_lower` without a version is a mistake and RED, never "no filter" (C3 R1 check).
#[test]
fn strictly_lower_without_a_version_is_red() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    assert_eq!(scan(&s).unwrap().entries, 3);
    apply(&w.apply_args(&s)).unwrap();
    let mut a = strict(&w, fake(&w, "fake-ok.sh", 0), 9, "0.0.7");
    a.version = None;
    let e = gate(&a).unwrap_err().to_string();
    assert!(e.contains("--strictly-lower needs --version"), "{e}");
}

/// A per-crate tag run (`require_baseline`): a crate with no lower registry version has NO baseline, and that is RED (A1 must), never a silent pass.
#[test]
fn a_per_crate_release_without_a_baseline_is_red() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    scan(&s).unwrap();
    apply(&w.apply_args(&s)).unwrap();
    let mut a = strict(&w, fake(&w, "g.sh", 1), 4, "0.0.7");
    a.require_baseline = true;
    let e = gate(&a).unwrap_err().to_string();
    assert!(e.contains("no baseline") && e.contains("per-crate"), "{e}");
}

/// The first per-crate tag of a crate that the lockstep release published: the lockstep version is the baseline (the newest registry version below the new one), green as a breaking step (0.0.7 -> 0.0.8).
#[test]
fn the_first_per_crate_tag_takes_the_lockstep_version_as_its_baseline() {
    let mut w = World::new();
    w.release("0.0.7", 41);
    w.release("0.0.8", 42);
    let s = w.scan_args();
    scan(&s).unwrap();
    apply(&w.apply_args(&s)).unwrap();
    let mut a = strict(&w, fake(&w, "ok.sh", 0), 5, "0.0.8");
    a.require_baseline = true;
    assert!(matches!(
        gate(&a).unwrap(),
        Outcome::BreakingStep(v, _) if v.to_string() == "0.0.7"
    ));
}
