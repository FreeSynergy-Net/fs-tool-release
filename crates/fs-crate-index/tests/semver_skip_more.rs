//! Pattern: none (integration test: the `semver-skip` line in the semver gate, part 2).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)
#![allow(clippy::many_single_char_names)] // short names for the fixtures of a test

mod skip_support;
mod support;

use std::fs;

use fs_crate_index::scan;
use fs_crate_index::waiver::Waiver;
use fs_crate_index::{gate_skipping, SkipRun};
use skip_support::{api, args, fake, go, pass, skips, world, Ctx};
use support::World;
use support::{ok, run};

#[test]
fn m7_the_notice_goes_to_the_step_summary_green_and_red() {
    let mut w = world();
    let (bin, _) = fake(&w, false);
    let sum = w.root.join("summary.md");
    let s = skips(&["demo-app xcap"]);
    let want = "feature xcap of demo-app 0.1.0 NOT semver-checked here (checked in owner/demo/check/all): because it is checked there";
    let green = api("success");
    go(
        &mut w,
        "demo-app",
        &bin,
        &Ctx {
            skips: &s,
            api: &green,
            summary: Some(&sum),
        },
        &[],
    )
    .unwrap();
    assert!(fs::read_to_string(&sum).unwrap().contains(want));
    fs::remove_file(&sum).unwrap();
    let red = api("failure");
    assert!(go(
        &mut w,
        "demo-app",
        &bin,
        &Ctx {
            skips: &s,
            api: &red,
            summary: Some(&sum)
        },
        &[]
    )
    .is_err());
    assert!(
        fs::read_to_string(&sum).unwrap().contains(want),
        "also on a red run"
    );
}

#[test]
fn m8_a_waiver_never_covers_a_skipped_feature_and_a_skip_never_turns_red_green() {
    let mut w = world();
    let (bin, _) = fake(&w, false);
    let (s, a) = (skips(&["demo-app xcap"]), api("success"));
    let c = Ctx {
        skips: &s,
        api: &a,
        summary: None,
    };
    let with_version = |w: &mut World, passes: &[Waiver], c: &Ctx| {
        let run = SkipRun {
            skips: c.skips,
            package_skips: &[],
            pointers: None,
            api: c.api,
            repo: "owner/demo",
            tag: "v0.0.8",
            commit: "abc",
            summary: None,
        };
        // only the version moves (the features of the world stay in the manifests)
        for c in ["demo-base", "demo-lib", "demo-app"] {
            let m = w.src.join(c).join("Cargo.toml");
            fs::write(
                &m,
                fs::read_to_string(&m)
                    .unwrap()
                    .replace("\"0.1.0\"", "\"0.1.1\""),
            )
            .unwrap();
        }
        let mut x = args(w, "demo-app", &bin);
        x.version = Some("0.1.1".parse().unwrap());
        gate_skipping(&x, passes, Some(&run))
    };
    // the finding the pass names would live only in the skipped feature: the tool is green, the pass matched nothing = RED
    let e = with_version(&mut w, &[pass()], &c).unwrap_err();
    assert!(format!("{e:#}").contains("matched nothing"), "{e:#}");
    // control: no pass, green
    assert!(with_version(&mut w, &[], &c).is_ok());
    // a red tool run with a skip stays red when no pass covers it
    let red = w.root.join("always-red.sh");
    fs::write(
        &red,
        "#!/bin/sh\necho '--- failure enum_missing: x'\nexit 1\n",
    )
    .unwrap();
    ok(&run(&w.root, "chmod", &["+x", red.to_str().unwrap()], &[]));
    assert!(go(&mut w, "demo-app", &red, &c, &[pass()]).is_err());
}

#[test]
fn scan_reads_the_skip_lines_and_applies_them_a_line_for_a_missing_feature_is_red() {
    let mut w = World::new();
    w.release("0.1.0", 42);
    fs::write(
        &w.allow,
        "owner/demo 0.1.0 demo-base demo-lib demo-app\nsemver-skip demo-app xcap checked-in=owner/demo/check/all because it is checked there\n",
    )
    .unwrap();
    let s = w.scan_args();
    let r = scan(&s).unwrap();
    assert!(
        r.error
            .as_deref()
            .unwrap_or("")
            .contains("stale semver-skip"),
        "{:?}",
        r.error
    );
    assert!(r.entries < 3, "demo-app must not be planned");
}

#[test]
fn m9_the_publisher_path_ignores_skips_even_with_an_allow_file_that_has_one() {
    let mut w = world();
    let line =
        "semver-skip demo-app xcap checked-in=owner/demo/check/all because it is checked there\n";
    for p in [w.allow.clone(), w.reg.join("allowed-sources.txt")] {
        let old = fs::read_to_string(&p)
            .unwrap_or_else(|_| "owner/demo 0.1.0 demo-base demo-lib demo-app\n".into());
        fs::write(&p, format!("{old}{line}")).unwrap();
    }
    let (bin, log) = fake(&w, false);
    let a = args(&mut w, "demo-app", &bin);
    let code = fs_crate_index::main_with(
        [
            "fs-crate-index",
            "semver",
            "--registry",
            &a.registry,
            "--package",
            "demo-app",
            "--source",
            a.source.to_str().unwrap(),
            "--semver-checks",
            bin.to_str().unwrap(),
            "--work-dir",
            a.work_dir.to_str().unwrap(),
        ]
        .map(String::from)
        .to_vec(),
    );
    assert_eq!(code, 0);
    assert!(fs_crate_index::gate(&args(&mut w, "demo-app", &bin)).is_ok());
    let t = fs::read_to_string(log).unwrap();
    assert!(
        !t.contains("--only-explicit-features") && !t.contains("features"),
        "{t}"
    );
}
