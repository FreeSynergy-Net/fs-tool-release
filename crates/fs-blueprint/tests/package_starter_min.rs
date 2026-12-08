#![cfg(target_os = "linux")]
//! Pattern: none (test). `starter_min` of `[program]` is the lowest `fs-starter` the program needs: the made RPM says `Requires: fs-starter >= <highest of floor, manifest, option>`
//! (read back with the system `rpm -qpR`); a value below the floor or no `x.y.z` stops the package with a code and no file. fs-blueprint builds no deb (checked: no deb code in `src/`).
mod common;
use common::{cli, data, have_rpm, rpm, scratch};
use std::path::{Path, PathBuf};

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

/// Builds the demo package with `starter_min = <value>` in `[program]` (no line when `None`) and `more` options; returns code, text, package.
fn make(name: &str, value: Option<&str>, more: &[&str]) -> (i32, String, PathBuf) {
    let dir = scratch(name);
    copy(&data("ok"), &dir);
    let file = dir.join("scaffold.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let extra = value.map_or(String::new(), |v| format!("starter_min = \"{v}\"\n"));
    std::fs::write(
        &file,
        text.replacen("[program]\n", &format!("[program]\n{extra}"), 1),
    )
    .unwrap();
    let out = dir.join("out");
    let (bp, o) = (
        file.to_str().unwrap().to_string(),
        out.to_str().unwrap().to_string(),
    );
    let mut w = vec!["package", "rpm", &bp, "--out", &o];
    w.extend_from_slice(more);
    let (code, so, se) = cli(&w);
    (
        code,
        format!("{so}{se}"),
        out.join("fs-demo-0.0.1-1.noarch.rpm"),
    )
}

fn requires(name: &str, value: Option<&str>, more: &[&str]) -> String {
    let (code, text, f) = make(name, value, more);
    assert_eq!(code, 0, "{text}");
    rpm(&["-qpR"], &f)
}

#[test]
fn the_manifest_value_is_the_lowest_fs_starter() {
    if !have_rpm() {
        return;
    }
    let req = requires("sm-high", Some("0.0.21"), &[]);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.21"), "{req}");
    assert!(!req.contains("fs-starter >= 0.0.14"), "{req}");
}

#[test]
fn without_the_field_the_floor_stays() {
    if !have_rpm() {
        return;
    }
    let req = requires("sm-none", None, &[]);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.14"), "{req}");
}

#[test]
fn the_highest_of_manifest_and_option_wins() {
    if !have_rpm() {
        return;
    }
    // option lower than the manifest: the manifest wins (the option can only raise)
    let req = requires("sm-opt-low", Some("0.0.21"), &["--starter-min", "0.0.19"]);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.21"), "{req}");
    // option higher: the option wins
    let req = requires("sm-opt-high", Some("0.0.21"), &["--starter-min", "0.0.22"]);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.22"), "{req}");
    // a number, not a text: 0.0.100 is higher than 0.0.99
    let req = requires("sm-num", Some("0.0.99"), &["--starter-min", "0.0.100"]);
    assert!(req.lines().any(|l| l == "fs-starter >= 0.0.100"), "{req}");
}

#[test]
fn a_bad_value_stops_the_package_with_a_code() {
    for (name, v, code) in [
        (
            "sm-low",
            "0.0.9",
            "starter-min-too-low{found=0.0.9, floor=0.0.14}",
        ),
        (
            "sm-bad",
            "0.11",
            "semver-invalid{key=program.starter_min, found=0.11}",
        ),
        (
            "sm-word",
            "latest",
            "semver-invalid{key=program.starter_min, found=latest}",
        ),
    ] {
        let (rc, text, f) = make(name, Some(v), &[]);
        assert_ne!(rc, 0, "{name}: {text}");
        assert!(text.contains(code), "{name}: {text}");
        assert!(!f.exists(), "{name}");
    }
}

#[test]
fn the_error_has_a_text_in_both_languages() {
    for lang in ["en", "de"] {
        let dir = scratch(&format!("sm-lang-{lang}"));
        copy(&data("ok"), &dir);
        let file = dir.join("scaffold.toml");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(
            &file,
            text.replacen("[program]\n", "[program]\nstarter_min = \"0.0.13\"\n", 1),
        )
        .unwrap();
        let (bp, o) = (
            file.to_str().unwrap().to_string(),
            dir.join("out").to_str().unwrap().to_string(),
        );
        let (_, so, se) = cli(&["package", "rpm", &bp, "--out", &o, "--lang", lang]);
        let all = format!("{so}{se}");
        assert!(
            all.contains(if lang == "en" {
                "is below 0.0.14"
            } else {
                "liegt unter 0.0.14"
            }),
            "{lang}: {all}"
        );
    }
}
