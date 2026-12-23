//! Pattern: none (integration test: break with a fitting version step = green, break without = red; fail closed everywhere else).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;
use std::path::PathBuf;

use fs_crate_index::{apply, gate, scan, yank, Outcome, SemverArgs, YankArgs};
use support::{ok, run, World};

/// A `cargo-semver-checks` for a source WITH a break: red with `--release-type minor`, green with `major` (what the real v0.51.0 does).
fn breaking(w: &World) -> PathBuf {
    script(
        w,
        "breaking",
        "case \"$*\" in *'--release-type major'*) exit 0;; esac\necho breaking change\nexit 100",
    )
}

fn script(w: &World, name: &str, body: &str) -> PathBuf {
    let bin = w.root.join(format!("{name}.sh"));
    fs::write(&bin, format!("#!/bin/sh\n{body}\n")).unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    bin
}

fn published(version: &str) -> World {
    let mut w = World::new();
    fs::write(
        &w.allow,
        format!("owner/demo {version} demo-base demo-lib demo-app\n"),
    )
    .unwrap();
    enter(&mut w, version);
    w
}

fn enter(w: &mut World, version: &str) {
    w.release(version, 1);
    let s = w.scan_args();
    let rep = scan(&s).unwrap();
    assert!(rep.error.is_none() && rep.entries == 3, "{rep:?}");
    apply(&w.apply_args(&s)).unwrap();
}

/// The gate for a source in `manifest`, called with `--version arg`.
fn call(w: &mut World, manifest: &str, arg: Option<&str>, bin: PathBuf) -> anyhow::Result<Outcome> {
    w.write_crates(manifest, 2);
    w.n += 1;
    gate(&SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: "demo-base".into(),
        source: w.src.clone(),
        version: arg.map(|v| v.parse().unwrap()),
        semver_checks: Some(bin),
        work_dir: w.root.join(format!("step-work-{}", w.n)),
        strictly_lower: false,
        require_baseline: false,
    })
}

fn red(r: anyhow::Result<Outcome>, what: &str) {
    let e = format!("{:#}", r.expect_err(what));
    assert!(e.contains("semver gate RED"), "{what}: {e}");
}

#[test]
fn a_break_with_a_fitting_step_is_green_and_says_so() {
    for (base, new) in [
        ("0.1.0", "0.2.0"),
        ("0.0.7", "0.0.8"),
        ("0.1.5", "1.0.0"),
        ("1.2.0", "2.0.0"),
    ] {
        let mut w = published(base);
        let bin = breaking(&w);
        for arg in [Some(new), None] {
            let line = call(&mut w, new, arg, bin.clone())
                .unwrap()
                .line("demo-base");
            assert!(
                line.contains("breaking step") && line.contains(new),
                "{base} {new}: {line}"
            );
        }
    }
}

#[test]
fn a_break_without_a_fitting_step_is_red() {
    for (base, new) in [("0.1.0", "0.1.1"), ("1.0.0", "1.1.0"), ("1.0.0", "1.0.1")] {
        let mut w = published(base);
        let bin = breaking(&w);
        red(call(&mut w, new, Some(new), bin), new);
    }
}

#[test]
fn not_increased_pre_release_or_a_version_that_is_not_the_manifest_one_is_red() {
    let mut w = published("0.1.0");
    let bin = breaking(&w);
    red(call(&mut w, "0.1.0", None, bin.clone()), "unchanged");
    red(call(&mut w, "0.0.9", None, bin.clone()), "lower");
    red(
        call(&mut w, "0.2.0-rc.1", Some("0.2.0-rc.1"), bin.clone()),
        "pre-release",
    );
    // the caller claims 0.2.0, the checked package says 0.1.1
    red(
        call(&mut w, "0.1.1", Some("0.2.0"), bin.clone()),
        "claimed version",
    );
    enter(&mut w, "0.2.0");
    // already published: not an increase, although an older baseline exists
    red(
        call(&mut w, "0.2.0", Some("0.2.0"), bin.clone()),
        "published already",
    );
    // a yanked version counts for the step: 0.2.1 is compatible with it
    yank(&YankArgs {
        registry_dir: w.reg.clone(),
        krate: "demo-base".into(),
        version: "0.2.0".parse().unwrap(),
        reason: "test".into(),
    })
    .unwrap();
    red(
        call(&mut w, "0.2.1", Some("0.2.1"), bin),
        "after a yanked 0.2.0",
    );
}

#[test]
fn a_tool_error_on_a_breaking_step_stays_red_and_without_the_tool_it_is_not_run() {
    let mut w = published("0.1.0");
    let bin = script(&w, "broken", "echo error: could not compile\nexit 101");
    red(call(&mut w, "0.2.0", Some("0.2.0"), bin), "tool error");
    let a = SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: "demo-base".into(),
        source: w.src.clone(),
        version: Some("0.2.0".parse().unwrap()),
        semver_checks: None,
        work_dir: w.root.join("step-notrun"),
        strictly_lower: false,
        require_baseline: false,
    };
    assert!(matches!(gate(&a).unwrap(), Outcome::NotRun(_)));
}

#[test]
fn two_compatible_new_versions_in_one_run_the_second_waits_until_the_first_is_the_baseline() {
    let mut w = published("0.1.0");
    w.release("0.2.0", 2);
    w.release("0.2.1", 3);
    let mut s = w.scan_args();
    s.semver_checks = Some(breaking(&w));
    let rep = scan(&s).unwrap();
    assert!(rep.error.is_none() && rep.entries == 3, "{rep:?}");
    assert!(
        rep.notes
            .iter()
            .any(|n| n.starts_with("DEFERRED") && n.contains("0.2.1")),
        "{rep:?}"
    );
    apply(&w.apply_args(&s)).unwrap();
    // next run: 0.2.1 is compared with 0.2.0 and the break is seen
    let mut s = w.scan_args();
    s.semver_checks = Some(breaking(&w));
    let rep = scan(&s).unwrap();
    assert!(
        rep.error
            .as_deref()
            .is_some_and(|e| e.contains("against registry version 0.2.0")),
        "{rep:?}"
    );
}

/// Registry with `old` and, after it, `new` (both entered; the second with a `cargo-semver-checks` that finds nothing).
fn two_published(old: &str, new: &str) -> World {
    let mut w = published(old);
    fs::write(
        &w.allow,
        format!("owner/demo {new} demo-base demo-lib demo-app\n"),
    )
    .unwrap();
    w.release(new, 2);
    let mut s = w.scan_args();
    s.semver_checks = Some(script(&w, "clean", "exit 0"));
    let rep = scan(&s).unwrap();
    assert!(rep.error.is_none(), "{rep:?}");
    apply(&w.apply_args(&s)).unwrap();
    w
}

#[test]
fn a_run_after_the_publish_keeps_the_type_of_the_baseline_that_is_used() {
    // path 1: the registry holds 0.1.0 and 0.2.0; a branch at 0.2.0 is compared with the release itself (`minor`): a break made after the release is RED
    let mut w = two_published("0.1.0", "0.2.0");
    let bin = breaking(&w);
    red(
        call(&mut w, "0.2.0", Some("0.2.0"), bin.clone()),
        "released head with a break",
    );
    // path 2: the tag run (strictly lower) is compared with 0.1.0: the step 0.1 -> 0.2 may break (`major`), green and said so
    w.write_crates("0.2.0", 2);
    w.n += 1;
    let line = gate(&SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: "demo-base".into(),
        source: w.src.clone(),
        version: Some("0.2.0".parse().unwrap()),
        semver_checks: Some(bin),
        work_dir: w.root.join(format!("step-work-{}", w.n)),
        strictly_lower: true,
        require_baseline: false,
    })
    .unwrap()
    .line("demo-base");
    assert!(
        line.contains("breaking step") && line.contains("0.2.0"),
        "{line}"
    );
}
