//! Pattern: none (integration test: the ONE semver gate, three cases: no version = green and said so, a version = compared, registry not reachable = RED with its own text).

mod support;

use std::fs;
use std::path::PathBuf;

use fs_crate_index::{apply, gate, scan, Outcome, SemverArgs};
use support::{ok, run, World};

fn fake(w: &World, exit: u8) -> (PathBuf, PathBuf) {
    let bin = w.root.join(format!("fake-semver-{exit}.sh"));
    let log = w.root.join(format!("semver-args-{exit}.txt"));
    fs::write(
        &bin,
        format!("#!/bin/sh\necho \"$@\" >> {}\nexit {exit}\n", log.display()),
    )
    .unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    (bin, log)
}

fn args(w: &mut World, registry: &str, bin: Option<PathBuf>) -> SemverArgs {
    w.n += 1;
    SemverArgs {
        registry: registry.into(),
        package: "demo-base".into(),
        source: w.src.clone(),
        version: None,
        semver_checks: bin,
        work_dir: w.root.join(format!("semver-work-{}", w.n)),
    }
}

fn entered(w: &mut World) {
    w.release("0.0.7", 42);
    let s = w.scan_args();
    assert_eq!(scan(&s).unwrap().entries, 3);
    apply(&w.apply_args(&s)).unwrap();
}

#[test]
fn case_1_registry_without_the_crate_is_green_and_says_no_baseline() {
    let mut w = World::new();
    let (bin, log) = fake(&w, 0);
    let reg = w.reg.to_string_lossy().into_owned();
    let o = gate(&args(&mut w, &reg, Some(bin))).unwrap();
    assert_eq!(o, Outcome::NoBaseline);
    assert!(o
        .line("demo-base")
        .contains("no baseline: first registry version"));
    assert!(
        !log.exists(),
        "cargo-semver-checks is not called without a baseline"
    );
}

#[test]
fn case_2_registry_with_a_version_compares_with_the_newest_one_by_baseline_root_not_a_tag() {
    let mut w = World::new();
    entered(&mut w);
    let (bin, log) = fake(&w, 0);
    // by directory and by clone URL (the early signal of a publisher repo has only the URL)
    for reg in [w.reg.to_string_lossy().into_owned(), w.url.clone()] {
        let o = gate(&args(&mut w, &reg, Some(bin.clone()))).unwrap();
        assert_eq!(o, Outcome::Compared("0.0.7".parse().unwrap()), "{reg}");
    }
    let text = fs::read_to_string(&log).unwrap();
    assert_eq!(text.lines().count(), 2);
    assert!(
        text.contains("--release-type minor")
            && text.contains("--baseline-root")
            && text.contains("-p demo-base"),
        "{text}"
    );
    assert!(
        text.contains("baseline-demo-base-0.0.7/demo-base-0.0.7"),
        "{text}"
    );
    assert!(!text.contains("--baseline-rev"), "never a git tag: {text}");
    // MUTANT-like counter-test: the same call with a red semver-checks is RED
    let (red, _) = fake(&w, 1);
    let dir = w.reg.to_string_lossy().into_owned();
    let e = gate(&args(&mut w, &dir, Some(red))).unwrap_err();
    assert!(format!("{e:#}").contains("semver gate RED"), "{e:#}");
    // a baseline without a binary is NOT RUN, never green
    let o = gate(&args(&mut w, &dir, None)).unwrap();
    assert!(matches!(o, Outcome::NotRun(_)) && o.line("demo-base").contains("NOT RUN"));
}

#[test]
fn case_3_registry_not_reachable_is_red_with_its_own_text() {
    let mut w = World::new();
    let (bin, log) = fake(&w, 0);
    for reg in [
        format!("file://{}/missing-registry", w.root.display()),
        w.root.join("not-a-registry").to_string_lossy().into_owned(),
    ] {
        fs::create_dir_all(w.root.join("not-a-registry")).unwrap();
        let e = format!(
            "{:#}",
            gate(&args(&mut w, &reg, Some(bin.clone()))).unwrap_err()
        );
        assert!(
            e.contains("NOT REACHABLE") || e.contains("NOT READABLE"),
            "{e}"
        );
        assert!(
            !e.contains("first registry version") && !e.contains("baseline:"),
            "never confused with case 1: {e}"
        );
    }
    assert!(!log.exists());
}

#[test]
fn a_checked_branch_cannot_switch_a_lint_off_in_its_manifest() {
    let mut w = World::new();
    entered(&mut w);
    let (bin, log) = fake(&w, 0);
    let reg = w.reg.to_string_lossy().into_owned();
    let manifest = w.src.join("demo-base/Cargo.toml");
    let orig = fs::read_to_string(&manifest).unwrap();
    // allowed: NO lint table (r3, M3: not even `warn`, the filter by type is not built)
    assert!(gate(&args(&mut w, &reg, Some(bin.clone()))).is_ok());
    let with =
        |lints: &str| format!("{orig}\n[package.metadata.cargo-semver-checks.lints]\n{lints}\n");
    // MUTANT: a lint set to allow (any lint, also a table form), a warn for another lint, a workspace-level table: RED, cargo-semver-checks is not even called
    let n = fs::read_to_string(&log).unwrap().lines().count();
    for bad in [
        with("enum_variant_added = \"warn\""),
        format!("{orig}\n[lints.cargo-semver-checks]\nenum_variant_added = \"allow\"\n"),
        with("enum_variant_missing = \"allow\""),
        with("enum_variant_added = \"allow\""),
        with("enum_missing = \"warn\""),
        with("function_missing = { level = \"allow\" }"),
    ] {
        fs::write(&manifest, bad).unwrap();
        let e = format!(
            "{:#}",
            gate(&args(&mut w, &reg, Some(bin.clone()))).unwrap_err()
        );
        assert!(e.contains("changes the gate"), "{e}");
    }
    fs::write(&manifest, &orig).unwrap();
    fs::write(
        w.src.join("Cargo.toml"),
        format!(
            "{}\n[workspace.metadata.cargo-semver-checks.lints]\nenum_missing = \"allow\"\n",
            fs::read_to_string(w.src.join("Cargo.toml")).unwrap()
        ),
    )
    .unwrap();
    assert!(
        gate(&args(&mut w, &reg, Some(bin))).is_err(),
        "workspace table too"
    );
    assert_eq!(
        fs::read_to_string(&log).unwrap().lines().count(),
        n,
        "no call after a red manifest"
    );
}

/// Live find (first real runner run, fs-types `semver`): the action calls the gate once per package with the SAME work dir. The second call died with
/// `git clone`: "destination path ... registry already exists". Now the clone is replaced; "not reachable" stays red and is never "no baseline".
#[test]
fn one_work_dir_for_several_packages_in_a_row_each_case_stays_correct() {
    let mut w = World::new();
    entered(&mut w);
    let (bin, _log) = fake(&w, 0);
    let shared = w.root.join("semver-shared");
    let call = |w: &mut World, reg: &str, pkg: &str| {
        let mut a = args(w, reg, Some(bin.clone()));
        a.package = pkg.into();
        a.work_dir = shared.clone();
        gate(&a)
    };
    let url = w.url.clone();
    // 1st package: a baseline exists; 2nd package, same work dir: compared too; 3rd: a crate not in the registry = case 1, still green
    assert_eq!(
        call(&mut w, &url, "demo-base").unwrap(),
        Outcome::Compared("0.0.7".parse().unwrap())
    );
    assert_eq!(
        call(&mut w, &url, "demo-lib").unwrap(),
        Outcome::Compared("0.0.7".parse().unwrap())
    );
    assert_eq!(
        call(&mut w, &url, "demo-not-yet").unwrap(),
        Outcome::NoBaseline
    );
    // the registry is gone: a stale clone in the shared work dir must NOT hide it as "no baseline"
    let gone = format!("file://{}/missing-registry", w.root.display());
    let e = format!("{:#}", call(&mut w, &gone, "demo-not-yet").unwrap_err());
    assert!(e.contains("NOT REACHABLE"), "{e}");
    assert!(!e.contains("first registry version"), "{e}");
}

/// Review r2, M1: the first fix deleted ANY `<work-dir>/registry`. Now a foreign `registry` (with a file) stays untouched, the result is still correct, our own clone is gone after the call.
#[test]
fn a_foreign_registry_directory_in_the_work_dir_is_never_touched() {
    let mut w = World::new();
    entered(&mut w);
    let (bin, _log) = fake(&w, 0);
    let shared = w.root.join("semver-foreign");
    let foreign = shared.join("registry");
    fs::create_dir_all(&foreign).unwrap();
    fs::write(foreign.join("precious.txt"), "mine").unwrap();
    let url = w.url.clone();
    let mut a = args(&mut w, &url, Some(bin));
    a.work_dir = shared.clone();
    for _ in 0..2 {
        assert_eq!(
            gate(&a).unwrap(),
            Outcome::Compared("0.0.7".parse().unwrap())
        );
        assert_eq!(
            fs::read_to_string(foreign.join("precious.txt")).unwrap(),
            "mine"
        );
    }
    let left: Vec<String> = fs::read_dir(&shared)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("registry-"))
        .collect();
    assert!(left.is_empty(), "own clone must be removed: {left:?}");
    // a missing registry is still RED "NOT REACHABLE", and the foreign directory is still there
    a.registry = format!("file://{}/missing-registry", w.root.display());
    let e = format!("{:#}", gate(&a).unwrap_err());
    assert!(
        e.contains("NOT REACHABLE") && !e.contains("first registry version"),
        "{e}"
    );
    assert!(foreign.join("precious.txt").is_file());
}

/// Review r2, M1: `--work-dir ""` (= the current directory) deletes nothing: an existing `./registry` of the caller stays.
#[test]
fn an_empty_work_dir_deletes_nothing() {
    let mut w = World::new();
    entered(&mut w);
    let (bin, _log) = fake(&w, 0);
    let url = w.url.clone();
    let mut a = args(&mut w, &url, Some(bin));
    a.work_dir = PathBuf::new();
    let own = PathBuf::from("registry");
    assert!(!own.exists(), "the test dir must not have a ./registry");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("precious.txt"), "mine").unwrap();
    let r = gate(&a);
    let kept = own.join("precious.txt").is_file();
    fs::remove_dir_all(&own).unwrap();
    fs::remove_dir_all("baseline-demo-base-0.0.7").unwrap();
    assert!(kept, "a foreign ./registry must stay");
    assert_eq!(r.unwrap(), Outcome::Compared("0.0.7".parse().unwrap()));
}

#[test]
fn a_version_input_that_differs_from_the_manifest_is_red_and_an_equal_one_is_green() {
    let mut w = World::new();
    entered(&mut w);
    let (bin, _log) = fake(&w, 0);
    let reg = w.reg.to_string_lossy().into_owned();
    // the manifest says 0.0.7 (the entered release); the tool itself would be green
    for new in ["0.0.8", "0.1.0", "9.9.9"] {
        let mut a = args(&mut w, &reg, Some(bin.clone()));
        a.version = Some(new.parse().unwrap());
        let e = format!("{:#}", gate(&a).unwrap_err());
        assert!(
            e.contains("semver gate RED") && e.contains("differs from the manifest version"),
            "{new}: {e}"
        );
    }
    // equal to the manifest: no earlier registry version exists below 0.0.7 -> checked, green
    w.write_crates("0.0.8", 43);
    let mut a = args(&mut w, &reg, Some(bin));
    a.version = Some("0.0.8".parse().unwrap());
    let o = gate(&a).unwrap();
    assert!(
        matches!(o, Outcome::BreakingStep(..)) || matches!(o, Outcome::Compared(_)),
        "{o:?}"
    );
}

/// The survey case: the registry already holds the version of the head (0.0.7 here); the head is that release (or a checklist-only commit on it), so the baseline is
/// 0.0.7 itself, never the predecessor.
#[test]
fn a_released_version_of_the_head_is_its_own_baseline() {
    let mut w = World::new();
    entered(&mut w);
    let (bin, log) = fake(&w, 0);
    let reg = w.reg.to_string_lossy().into_owned();
    let mut a = args(&mut w, &reg, Some(bin));
    a.version = Some("0.0.7".parse().unwrap());
    let o = gate(&a).unwrap();
    assert_eq!(o, Outcome::Compared("0.0.7".parse().unwrap()));
    let text = fs::read_to_string(&log).unwrap();
    assert!(
        text.contains("baseline-demo-base-0.0.7/demo-base-0.0.7"),
        "{text}"
    );
}
