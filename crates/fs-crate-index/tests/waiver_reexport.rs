//! Pattern: none (integration test with the real output of run 47811629673: fs-interfaces 0.5.4 against 0.5.3, items re-exported from fs-kernel-registry; `gh` prints ESC as `^[`, in the data file it is ESC again).
//! The 0.5.4 passes have expired and are test data now. The 0.6.2 output is a local run against 0.6.0 (path shortened); the shipped pass is for 0.6.3 and names baseline 0.6.1, which defines `Answer` the same way.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;
use std::path::PathBuf;

use fs_crate_index::waiver::{self, Waiver};
use fs_crate_index::{apply, finding, gate_with, scan, SemverArgs};
use semver::Version;
use support::{ok, run, World};

const REAL: &str = include_str!("data/semver-fs-interfaces-0.5.4.txt");
const EXPIRED: &str = include_str!("data/waivers-fs-interfaces-0.5.4.toml");
const ANSWER: &str = include_str!("data/semver-fs-interfaces-0.6.2.txt");

fn shipped(out: &str, pkg: &str, new: &str, base: &str) -> anyhow::Result<String> {
    let v = |s: &str| s.parse::<Version>().unwrap();
    let passes = waiver::parse(if new.starts_with("0.5.") {
        EXPIRED
    } else {
        waiver::SHIPPED
    })?;
    waiver::decide(pkg, Some(&v(new)), &v(base), out, &passes)
}

fn red(out: &str) -> String {
    format!(
        "{:#}",
        shipped(out, "fs-interfaces", "0.5.4", "0.5.3").unwrap_err()
    )
}

#[test]
fn the_real_output_is_read_completely_and_every_finding_is_printed_with_its_reason() {
    assert_eq!(finding::read(REAL).unwrap().len(), 8);
    let why = shipped(REAL, "fs-interfaces", "0.5.4", "0.5.3").unwrap();
    assert_eq!(why.lines().count(), 8, "{why}");
    for line in why.lines() {
        assert!(
            line.contains("moved unchanged to fs-kernel-registry")
                && line.contains("confirmed by freesynergy-32 (strategy), 07.12.2026"),
            "{line}"
        );
    }
    assert!(
        why.contains("fs_interfaces::object::Keyed of trait ConditionMaker"),
        "{why}"
    );
}

#[test]
fn another_step_or_crate_is_red() {
    for (pkg, new, base) in [
        ("fs-interfaces", "0.5.5", "0.5.3"),
        ("fs-interfaces", "0.5.4", "0.5.2"),
        ("fs-module", "0.5.4", "0.5.3"),
    ] {
        assert!(shipped(REAL, pkg, new, base).is_err(), "{pkg} {new} {base}");
    }
}

#[test]
fn another_item_another_trait_or_another_supertrait_is_red() {
    for (old, new) in [
        ("object::Refused,", "object::Other,"),
        ("of trait Link ", "of trait Other "),
        ("Keyed of trait Link ", "Other of trait Link "),
    ] {
        let e = red(&REAL.replacen(old, new, 1));
        assert!(e.contains("has no pass"), "{old}: {e}");
    }
}

#[test]
fn one_unreadable_finding_line_is_red_also_between_readable_ones() {
    for (old, new) in [
        ("of trait Handler in file", "of trait Handler somewhere"),
        ("of trait Link in file", "of trait Link somewhere"),
        (
            "  supertrait fs_interfaces::object::Keyed of trait Renderer",
            "supertrait Renderer",
        ),
        (
            "  supertrait fs_interfaces::object::Keyed of trait Renderer",
            "\n  supertrait fs_interfaces::object::Keyed of trait Renderer",
        ),
    ] {
        let e = red(&REAL.replacen(old, new, 1));
        assert!(e.contains("unreadable finding line"), "{old}: {e}");
    }
}

#[test]
fn an_entry_that_matched_nothing_is_red() {
    let without: String = REAL
        .lines()
        .filter(|l| !l.contains("of trait Link "))
        .fold(String::new(), |all, l| all + l + "\n");
    let e = red(&without);
    assert!(
        e.contains("matched nothing") && e.contains("of trait Link"),
        "{e}"
    );
}

#[test]
fn the_shipped_pass_for_answer_is_green_for_exactly_this_step() {
    let why = shipped(ANSWER, "fs-interfaces", "0.6.3", "0.6.1").unwrap();
    assert_eq!(why.lines().count(), 1, "{why}");
    assert!(
        why.contains("fs_interfaces::object::Answer")
            && why.contains("confirmed by Opus review REVIEW-dc-on-main-opus.md"),
        "{why}"
    );
    for (new, base) in [("0.6.2", "0.6.1"), ("0.6.3", "0.6.0"), ("0.6.3", "0.5.5")] {
        assert!(
            shipped(ANSWER, "fs-interfaces", new, base).is_err(),
            "{new} {base}"
        );
    }
    let other = ANSWER.replacen("object::Answer,", "object::Other,", 1);
    assert!(shipped(&other, "fs-interfaces", "0.6.3", "0.6.1").is_err());
}

/// A green tool run has no finding, so a pass for exactly this step is wrong and the gate says so.
#[test]
fn a_green_run_with_a_pass_for_the_step_is_red() {
    let mut w = World::new();
    w.release("0.1.0", 42);
    let s = w.scan_args();
    scan(&s).unwrap();
    apply(&w.apply_args(&s)).unwrap();
    let bin: PathBuf = w.root.join("green.sh");
    fs::write(&bin, "#!/bin/sh\nexit 0\n").unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    let passes: Vec<Waiver> = waiver::parse(
        "[[waiver]]\ncrate = \"demo-base\"\nversion = \"0.1.1\"\nbaseline = \"0.1.0\"\nlint = \"enum_missing\"\ntypes = [\"A\"]\nreason = \"r\"\n",
    )
    .unwrap();
    w.write_crates("0.1.1", 2);
    let args = SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: "demo-base".into(),
        source: w.src.clone(),
        version: Some("0.1.1".parse().unwrap()),
        semver_checks: Some(bin),
        work_dir: w.root.join("green-work"),
        strictly_lower: false,
        require_baseline: false,
    };
    let e = format!("{:#}", gate_with(&args, &passes).unwrap_err());
    assert!(e.contains("matched nothing"), "{e}");
    assert!(gate_with(&args, &[]).is_ok());
}
