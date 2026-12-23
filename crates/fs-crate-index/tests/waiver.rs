//! Pattern: none (integration test: the one-time pass of the semver gate; positive case and mutants: other type, other lint, other version/baseline/crate = RED).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use fs_crate_index::waiver::{self, Waiver};
use fs_crate_index::{apply, gate_with, scan, Outcome, SemverArgs};
use support::{ok, run, World};

/// A `cargo-semver-checks` that fails and prints findings: `(lint, type)` pairs in the real text layout.
fn red_with(w: &World, name: &str, findings: &[(&str, &str)]) -> PathBuf {
    let mut text = String::new();
    for (lint, ty) in findings {
        let _ = write!(
            text,
            "--- failure {lint}: some title ---\n\nDescription:\nlong text\n        ref: https://x\n\nFailed in:\n  enum {ty} in file /src/types_capnp.rs:12\n\n"
        );
    }
    let data = w.root.join(format!("{name}.txt"));
    fs::write(&data, text).unwrap();
    let bin = w.root.join(format!("{name}.sh"));
    fs::write(&bin, format!("#!/bin/sh\ncat {}\nexit 1\n", data.display())).unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    bin
}

fn pass() -> Vec<Waiver> {
    waiver::parse(
        r#"
[[waiver]]
crate = "demo-base"
version = "0.0.8"
baseline = "0.0.7"
lint = "enum_marked_non_exhaustive"
types = ["BasicType", "CommandKind"]
reason = "test reason"
"#,
    )
    .unwrap()
}

fn call(w: &mut World, bin: PathBuf, version: &str, passes: &[Waiver]) -> anyhow::Result<Outcome> {
    w.n += 1;
    w.write_crates(version, 2);
    gate_with(
        &SemverArgs {
            registry: w.reg.to_string_lossy().into_owned(),
            package: "demo-base".into(),
            source: w.src.clone(),
            version: Some(version.parse().unwrap()),
            semver_checks: Some(bin),
            work_dir: w.root.join(format!("waiver-work-{}", w.n)),
            strictly_lower: false,
            require_baseline: false,
        },
        passes,
    )
}

fn entered() -> World {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    assert_eq!(scan(&s).unwrap().entries, 3);
    apply(&w.apply_args(&s)).unwrap();
    w
}

#[test]
fn exactly_the_named_case_is_green_and_says_why() {
    let mut w = entered();
    let bin = red_with(
        &w,
        "ok",
        &[
            ("enum_marked_non_exhaustive", "BasicType"),
            ("enum_marked_non_exhaustive", "CommandKind"),
        ],
    );
    let o = call(&mut w, bin, "0.0.8", &pass()).unwrap();
    let line = o.line("demo-base");
    assert!(matches!(o, Outcome::Waived(..)), "{line}");
    assert!(
        line.contains("ONE-TIME PASS")
            && line.contains("passed on purpose")
            && line.contains("because: test reason"),
        "{line}"
    );
}

#[test]
fn mutant_a_other_type_with_the_same_lint_is_red() {
    let mut w = entered();
    for ty in ["ZoneKind", "TimeZone"] {
        let bin = red_with(&w, "a", &[("enum_marked_non_exhaustive", ty)]);
        let e = format!("{:#}", call(&mut w, bin, "0.0.8", &pass()).unwrap_err());
        assert!(e.contains("semver gate RED") && e.contains(ty), "{e}");
    }
    // one covered and one uncovered type in the same run: still red
    let bin = red_with(
        &w,
        "a2",
        &[
            ("enum_marked_non_exhaustive", "BasicType"),
            ("enum_marked_non_exhaustive", "ZoneKind"),
        ],
    );
    assert!(call(&mut w, bin, "0.0.8", &pass()).is_err());
}

#[test]
fn mutant_b_other_lint_for_the_same_type_is_red() {
    let mut w = entered();
    for lint in ["enum_variant_added", "enum_missing"] {
        let bin = red_with(&w, "b", &[(lint, "BasicType")]);
        assert!(call(&mut w, bin, "0.0.8", &pass()).is_err(), "{lint}");
    }
    // the passed lint plus another lint: red
    let bin = red_with(
        &w,
        "b2",
        &[
            ("enum_marked_non_exhaustive", "BasicType"),
            ("enum_variant_added", "BasicType"),
        ],
    );
    assert!(call(&mut w, bin, "0.0.8", &pass()).is_err());
}

#[test]
fn mutant_c_other_version_or_other_crate_is_red_the_pass_expires_by_itself() {
    let mut w = entered();
    let f = [("enum_marked_non_exhaustive", "BasicType")];
    for v in ["0.0.9", "0.1.0", "1.0.0"] {
        let bin = red_with(&w, "c", &f);
        assert!(call(&mut w, bin, v, &pass()).is_err(), "{v}");
    }
    // another crate (same version): the pass names demo-base only
    let mut other = pass();
    other[0].krate = "fs-other".into();
    let bin = red_with(&w, "c2", &f);
    assert!(call(&mut w, bin, "0.0.8", &other).is_err());
    // another baseline
    let mut other = pass();
    other[0].baseline = "0.0.6".parse().unwrap();
    let bin = red_with(&w, "c3", &f);
    assert!(call(&mut w, bin, "0.0.8", &other).is_err());
}

#[test]
fn unreadable_output_and_no_pass_file_entries_stay_red() {
    let mut w = entered();
    // a red run without findings (e.g. a build error) is never passed
    let bin = w.root.join("junk.sh");
    fs::write(&bin, "#!/bin/sh\necho error: could not compile\nexit 1\n").unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    assert!(call(&mut w, bin, "0.0.8", &pass()).is_err());
    // no passes at all
    let bin = red_with(&w, "np", &[("enum_marked_non_exhaustive", "BasicType")]);
    assert!(call(&mut w, bin, "0.0.8", &[]).is_err());
}

#[test]
fn the_shipped_file_names_exactly_the_one_case() {
    let all = waiver::parse(waiver::SHIPPED).unwrap();
    assert_eq!(
        all.len(),
        5,
        "five passes, not more (0.0.8, two of 0.1.0, fs-tasks-core 0.2.0, fs-interfaces 0.6.3)"
    );
    let p = &all[..1];
    assert_eq!(p[0].krate, "fs-types");
    assert_eq!(p[0].version.to_string(), "0.0.8");
    assert_eq!(p[0].baseline.to_string(), "0.0.7");
    assert_eq!(p[0].lint, "enum_marked_non_exhaustive");
    assert_eq!(p[0].types, ["BasicType", "CommandKind"]);
    assert!(p[0].reason.contains("ADR 0093"));
}

/// Live find (first CI run, run 46363787763): the runner forces colour, so the real output has `ESC[1mFailed in:ESC[0m`, repeated type lines and progress lines around.
#[test]
fn the_real_coloured_output_of_the_ci_runner_is_read() {
    let mut w = entered();
    let real = "--- failure enum_marked_non_exhaustive: enum marked #[non_exhaustive] ---\n\n\u{1b}[1mDescription:\u{1b}[0m\nA public enum has been marked.\n        ref: https://x\n       impl: https://y\n\n\u{1b}[1mFailed in:\u{1b}[0m\n  enum CommandKind in /home/runner/work/fs-types/fs-types/crates/fs-types/src/types_capnp.rs:1566\n  enum CommandKind in /home/runner/work/fs-types/fs-types/crates/fs-types/src/types_capnp.rs:1566\n  enum BasicType in /home/runner/work/fs-types/fs-types/crates/fs-types/src/types_capnp.rs:11\n\u{1b}[1m\u{1b}[32m    Building\u{1b}[0m fs-types v0.0.8 (current)\n\u{1b}[1m\u{1b}[31m     Summary\u{1b}[0m semver requires new major version: 1 major and 0 minor checks failed\n";
    let data = w.root.join("real.txt");
    fs::write(&data, real).unwrap();
    let bin = w.root.join("real.sh");
    fs::write(&bin, format!("#!/bin/sh\ncat {}\nexit 1\n", data.display())).unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    let o = call(&mut w, bin.clone(), "0.0.8", &pass()).unwrap();
    assert!(matches!(o, Outcome::Waived(..)), "{}", o.line("demo-base"));
    // the same real text for another version stays red
    assert!(call(&mut w, bin, "0.0.9", &pass()).is_err());
}

/// W1: the one bundled break 0.0.8 -> 0.1.0 (`struct_marked_non_exhaustive`), two crates, exactly these types.
#[test]
fn the_shipped_file_names_the_two_passes_of_0_1_0() {
    let all = waiver::parse(waiver::SHIPPED).unwrap();
    let w: Vec<_> = all
        .iter()
        .filter(|p| p.version.to_string() == "0.1.0")
        .collect();
    assert_eq!(w.len(), 2);
    for p in &w {
        assert_eq!(p.baseline.to_string(), "0.0.8");
        assert_eq!(p.lint, "struct_marked_non_exhaustive");
    }
    assert_eq!(w[0].krate, "fs-types");
    assert_eq!(
        w[0].types,
        [
            "CommandDescription",
            "FieldDescription",
            "RecordIssue",
            "TypeDescription"
        ]
    );
    assert_eq!(w[1].krate, "fs-conformance");
    assert_eq!(w[1].types, ["Failure", "MutantReport", "Report", "Skip"]);
}

/// T1 (C3-ENTSCHEID-step-konflikt point 5): fs-tasks-core 0.2.0 against baseline 0.1.5, exactly one type, nothing else.
#[test]
fn the_shipped_file_names_the_one_pass_of_fs_tasks_core_0_2_0() {
    let all = waiver::parse(waiver::SHIPPED).unwrap();
    let w: Vec<_> = all.iter().filter(|p| p.krate == "fs-tasks-core").collect();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].version.to_string(), "0.2.0");
    assert_eq!(w[0].baseline.to_string(), "0.1.5");
    assert_eq!(w[0].lint, "enum_marked_non_exhaustive");
    assert_eq!(w[0].types, ["Error"]);
    // the expired fs-module 0.5.0 pass is gone (a pass never renews itself)
    assert!(!all.iter().any(|p| p.krate == "fs-module"));
}
