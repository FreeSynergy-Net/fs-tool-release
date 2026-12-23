//! Pattern: none (integration test: the `semver-skip` line in the semver gate, part 1).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)
#![allow(clippy::many_single_char_names)] // short names for the fixtures of a test

mod skip_support;
mod support;

use std::collections::HashMap;
use std::fs;

use skip_support::{api, fake, go, skips, world, Api, Ctx};

#[test]
fn flags_are_explicit_per_side_each_from_its_own_manifest_and_never_all_features() {
    let mut w = world();
    let (bin, log) = fake(&w, false);
    let (s, a) = (skips(&["demo-app xcap"]), api("success"));
    go(
        &mut w,
        "demo-app",
        &bin,
        &Ctx {
            skips: &s,
            api: &a,
            summary: None,
        },
        &[],
    )
    .unwrap();
    let t = fs::read_to_string(log).unwrap();
    assert!(t.contains("--only-explicit-features"), "{t}");
    assert!(
        t.contains("--baseline-features conf") && !t.contains("--baseline-features conf2"),
        "{t}"
    );
    assert!(
        t.contains("--current-features conf2") && !t.contains("--current-features conf "),
        "{t}"
    );
    assert!(
        !t.contains("xcap") && !t.contains("--all-features") && !t.contains("--features"),
        "{t}"
    );
}

#[test]
fn without_a_skip_for_the_package_the_call_is_the_default_one() {
    let mut w = world();
    let (bin, log) = fake(&w, false);
    let (s, a) = (skips(&["demo-app xcap"]), api("success"));
    go(
        &mut w,
        "demo-lib",
        &bin,
        &Ctx {
            skips: &s,
            api: &a,
            summary: None,
        },
        &[],
    )
    .unwrap();
    let t = fs::read_to_string(log).unwrap();
    assert!(!t.contains("features"), "{t}");
}

#[test]
fn a_skip_touches_only_its_own_package_a_break_in_the_other_opt_in_feature_stays_red() {
    let mut w = world();
    let (bin, _) = fake(&w, true); // red whenever the features are NOT limited
    let (s, a) = (skips(&["demo-app xcap"]), api("success"));
    let c = Ctx {
        skips: &s,
        api: &a,
        summary: None,
    };
    assert!(go(&mut w, "demo-app", &bin, &c, &[]).is_ok());
    let e = go(&mut w, "demo-lib", &bin, &c, &[]).unwrap_err();
    assert!(format!("{e:#}").contains("RED"), "{e:#}");
}

#[test]
fn m4_a_stale_line_is_red_unknown_feature_and_unknown_package() {
    let mut w = world();
    let (bin, _) = fake(&w, false);
    let a = api("success");
    for line in ["demo-app nope", "demo-lib conf2"] {
        let s = skips(&[line]);
        let r = go(
            &mut w,
            line.split(' ').next().unwrap(),
            &bin,
            &Ctx {
                skips: &s,
                api: &a,
                summary: None,
            },
            &[],
        );
        assert!(format!("{:#}", r.unwrap_err()).contains("stale"), "{line}");
    }
    // a package that is not in the source workspace at all
    let s = skips(&["demo-app xcap"]);
    let mut gone = s.clone();
    gone[0].package = "ghost".into();
    assert!(go(
        &mut w,
        "ghost",
        &bin,
        &Ctx {
            skips: &gone,
            api: &a,
            summary: None
        },
        &[]
    )
    .is_err());
}

#[test]
fn m5_the_ci_job_must_be_success_at_the_tag_failure_or_unreadable_is_red() {
    let mut w = world();
    let (bin, log) = fake(&w, false);
    let s = skips(&["demo-app xcap"]);
    for bad in [api("failure"), api("cancelled"), Api(HashMap::new())] {
        let r = go(
            &mut w,
            "demo-app",
            &bin,
            &Ctx {
                skips: &s,
                api: &bad,
                summary: None,
            },
            &[],
        );
        assert!(r.is_err());
    }
    assert!(!log.exists(), "the tool must not run when K3 is red");
}

#[test]
fn a_skip_reachable_from_default_is_red() {
    let mut w = world();
    let app = w.src.join("demo-app/Cargo.toml");
    let t = fs::read_to_string(&app).unwrap();
    fs::write(
        &app,
        t.replace("xcap = []", "xcap = []\ndefault = [\"xcap\"]"),
    )
    .unwrap();
    let (bin, _) = fake(&w, false);
    let (s, a) = (skips(&["demo-app xcap"]), api("success"));
    let e = go(
        &mut w,
        "demo-app",
        &bin,
        &Ctx {
            skips: &s,
            api: &a,
            summary: None,
        },
        &[],
    )
    .unwrap_err();
    assert!(
        format!("{e:#}").contains("`default` enables `xcap`"),
        "{e:#}"
    );
}
