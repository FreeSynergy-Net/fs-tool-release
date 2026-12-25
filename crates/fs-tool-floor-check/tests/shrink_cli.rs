//! Red corpus of the floor gate: shrink-never, the real data file and the command line.

mod support;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use fs_tool_floor_check::{check, floor};
use support::{lock_with, scratch, tree, FLOOR, NONE};

// ---- shrink-never ----

fn shrink(current_good: Option<&str>, pinned_good: &str) -> Vec<String> {
    let make = |rows: &[(&str, &str)]| {
        let mut s = String::from("changed_by = \"x\"\n");
        for (c, v) in rows {
            write!(s, "[[floor]]\ncrate = \"{c}\"\nfirst_good = \"{v}\"\nreason = \"r\"\nadvisory = \"a\"\n").unwrap();
        }
        s
    };
    let dir = scratch("shrink");
    let current = dir.join("current.toml");
    let pinned = dir.join("pinned.toml");
    let rows: Vec<(&str, &str)> = current_good
        .map(|v| ("fs-a", v))
        .into_iter()
        .chain([("fs-new", "0.1.0")])
        .collect();
    fs::write(&current, make(&rows)).unwrap();
    fs::write(&pinned, make(&[("fs-a", pinned_good)])).unwrap();
    check(&dir, &current, Some(&pinned)).unwrap().findings
}

#[test]
fn shrink_lowered_is_red() {
    assert_eq!(
        shrink(Some("1.0.0"), "1.2.0"),
        ["floor: fs-a first_good lowered or removed against the pinned data"]
    );
}

#[test]
fn shrink_removed_is_red() {
    assert_eq!(shrink(None, "1.2.0").len(), 1);
}

#[test]
fn shrink_raised_and_equal_and_new_crate_are_green() {
    assert_eq!(shrink(Some("1.3.0"), "1.2.0"), NONE);
    assert_eq!(shrink(Some("1.2.0"), "1.2.0"), NONE);
}

#[test]
fn bad_pinned_file_is_not_run() {
    let dir = scratch("badpin");
    fs::write(dir.join("f.toml"), FLOOR).unwrap();
    fs::write(dir.join("p.toml"), "nope = ").unwrap();
    assert!(check(&dir, &dir.join("f.toml"), Some(&dir.join("p.toml"))).is_err());
}

// ---- the real data file and the command line ----

#[test]
fn real_data_file_has_the_one_row() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/security-floor.toml");
    let parsed = floor::parse(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(parsed.rows.len(), 1);
    assert_eq!(parsed.rows[0].krate, "fs-kernel-interfaces");
    assert_eq!(parsed.rows[0].first_good.to_string(), "0.11.0");
}

fn run(args: &[&Path]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_fs-floor-check"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn exit_codes() {
    let (green, data) = tree(
        Some(&lock_with(&[("fs-kernel-interfaces", "0.10.3")])),
        None,
    );
    let (code, out) = run(&[&green, Path::new("--floor"), &data]);
    assert_eq!((code, out.trim()), (0, "floor: 0 findings"));
    let (red, data) = tree(
        Some(&lock_with(&[("fs-kernel-interfaces", "0.10.2")])),
        None,
    );
    let (code, out) = run(&[&red, Path::new("--floor"), &data]);
    assert_eq!(code, 1);
    assert!(out.starts_with("floor: Cargo.lock:"));
    assert_eq!(
        run(&[&red, Path::new("--floor"), &red.join("missing.toml")]).0,
        2
    );
    assert_eq!(run(&[&red, Path::new("--bogus")]).0, 2);
    assert_eq!(run(&[&red]).0, 2);
}

#[test]
fn an_option_without_its_value_or_given_twice_is_not_run() {
    let (green, data) = tree(
        Some(&lock_with(&[("fs-kernel-interfaces", "0.10.3")])),
        None,
    );
    let (floor, pinned) = (Path::new("--floor"), Path::new("--pinned"));
    // `--pinned` as the last word must NOT switch the shrink-never check off and go green
    assert_eq!(run(&[&green, floor, &data, pinned]).0, 2);
    assert_eq!(run(&[&green, floor]).0, 2);
    // an option given twice, also with equal values
    assert_eq!(run(&[&green, floor, &data, floor, &data]).0, 2);
    assert_eq!(
        run(&[&green, floor, &data, pinned, &data, pinned, &data]).0,
        2
    );
    // a second root
    assert_eq!(run(&[&green, &green, floor, &data]).0, 2);
    // the same call with one of each is green
    assert_eq!(run(&[&green, floor, &data, pinned, &data]).0, 0);
}
