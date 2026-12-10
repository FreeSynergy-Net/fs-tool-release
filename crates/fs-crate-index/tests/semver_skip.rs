//! Pattern: none (integration test: the `semver-skip` line in the semver gate: flags per side, stale = RED, K3, notice, one package only, waiver and skip stay apart, the publisher path ignores skips).

#![allow(clippy::many_single_char_names)] // short names for the fixtures of a test

mod support;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use fs_crate_index::ci_job::GitHubApi;
use fs_crate_index::waiver::Waiver;
use fs_crate_index::{
    apply, gate_skipping, parse_allow_file, scan, Outcome, SemverArgs, SemverSkip, SkipRun,
};
use support::{ok, run, World};

struct Api(HashMap<String, String>);

impl GitHubApi for Api {
    fn get(&self, path: &str) -> anyhow::Result<String> {
        let key = path.split('?').next().unwrap();
        self.0
            .get(key)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("boom"))
    }
}

fn api(conclusion: &str) -> Api {
    Api(HashMap::from([
        (
            "repos/owner/demo/actions/runs".to_string(),
            r#"{"total_count":1,"workflow_runs":[{"id":7,"name":"check","head_branch":"v0.0.8"}]}"#
                .to_string(),
        ),
        (
            "repos/owner/demo/actions/runs/7/jobs".to_string(),
            format!(
                r#"{{"total_count":1,"jobs":[{{"name":"all","status":"completed","conclusion":"{conclusion}"}}]}}"#
            ),
        ),
    ]))
}

fn skips(lines: &[&str]) -> Vec<SemverSkip> {
    let mut text = String::from("owner/demo 0.0.7 demo-base demo-lib demo-app\n");
    for l in lines {
        writeln!(
            text,
            "semver-skip {l} checked-in=owner/demo/check/all because it is checked there"
        )
        .unwrap();
    }
    parse_allow_file(&text).unwrap().skips
}

/// A fake `cargo-semver-checks`: logs its arguments; red (exit 1) unless explicit features were asked for, i.e. unless the opt-in features are NOT part of the check.
fn fake(w: &World, picky: bool) -> (PathBuf, PathBuf) {
    let bin = w.root.join(format!("fake-{picky}.sh"));
    let log = w.root.join(format!("args-{picky}.txt"));
    let body = if picky {
        "case \"$*\" in *--only-explicit-features*) exit 0;; esac\necho '--- failure enum_missing: x'\nexit 1\n"
    } else {
        "exit 0\n"
    };
    fs::write(
        &bin,
        format!("#!/bin/sh\necho \"$@\" >> {}\n{body}", log.display()),
    )
    .unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    (bin, log)
}

/// Baseline 0.0.7 in the registry; the source then gets the feature `xcap` on demo-app and demo-lib and `conf` renamed to `conf2` on demo-app.
fn world() -> World {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    assert_eq!(scan(&s).unwrap().entries, 3);
    apply(&w.apply_args(&s)).unwrap();
    let app = w.src.join("demo-app/Cargo.toml");
    let t = fs::read_to_string(&app).unwrap();
    fs::write(&app, t.replace("conf = [", "xcap = []\nconf2 = [")).unwrap();
    let lib = w.src.join("demo-lib/Cargo.toml");
    let t = fs::read_to_string(&lib).unwrap();
    fs::write(&lib, format!("{t}\n[features]\nxcap = []\n")).unwrap();
    w
}

fn args(w: &mut World, pkg: &str, bin: &Path) -> SemverArgs {
    w.n += 1;
    SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: pkg.into(),
        source: w.src.clone(),
        version: None,
        semver_checks: Some(bin.to_path_buf()),
        work_dir: w.root.join(format!("sw-{}", w.n)),
    }
}

struct Ctx<'a> {
    skips: &'a [SemverSkip],
    api: &'a Api,
    summary: Option<&'a std::path::Path>,
}

fn go(w: &mut World, pkg: &str, bin: &Path, c: &Ctx, passes: &[Waiver]) -> anyhow::Result<Outcome> {
    let run = SkipRun {
        skips: c.skips,
        api: c.api,
        repo: "owner/demo",
        tag: "v0.0.8",
        commit: "abc",
        summary: c.summary,
    };
    gate_skipping(&args(w, pkg, bin), passes, Some(&run))
}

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

#[test]
fn m7_the_notice_goes_to_the_step_summary_green_and_red() {
    let mut w = world();
    let (bin, _) = fake(&w, false);
    let sum = w.root.join("summary.md");
    let s = skips(&["demo-app xcap"]);
    let want = "feature xcap of demo-app 0.0.7 NOT semver-checked here (checked in owner/demo/check/all): because it is checked there";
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

fn pass() -> Waiver {
    Waiver {
        krate: "demo-app".into(),
        version: "0.0.8".parse().unwrap(),
        baseline: "0.0.7".parse().unwrap(),
        lint: "enum_missing".into(),
        types: vec!["Hidden".into()],
        reason: "test".into(),
        confirmed_by: None,
    }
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
            api: c.api,
            repo: "owner/demo",
            tag: "v0.0.8",
            commit: "abc",
            summary: None,
        };
        let mut x = args(w, "demo-app", &bin);
        x.version = Some("0.0.8".parse().unwrap());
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
    w.release("0.0.7", 42);
    fs::write(
        &w.allow,
        "owner/demo 0.0.7 demo-base demo-lib demo-app\nsemver-skip demo-app xcap checked-in=owner/demo/check/all because it is checked there\n",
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
            .unwrap_or_else(|_| "owner/demo 0.0.7 demo-base demo-lib demo-app\n".into());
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
