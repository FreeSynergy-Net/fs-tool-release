#![cfg(target_os = "linux")]
//! Pattern: none (test). The `host` line of a sheet-only module becomes `Requires: fs-object-host >= <version>` of its package, written
//! once in the sheet; a text that is not `>= x.y` or `>= x.y.z` is an error and writes no rpm. No `host` line changes nothing.
mod common;
use common::{cli, have_rpm, rpm, scratch};
use std::path::{Path, PathBuf};

fn module(tag: &str, commands: &str) -> (PathBuf, PathBuf) {
    let d = scratch(tag);
    std::fs::create_dir_all(d.join("catalog")).unwrap();
    for (f, t) in [
        ("catalog/commands.json", commands),
        ("catalog/forms.json", "{}"),
        ("catalog/settings.toml", "version = \"0.1\"\nsetting = []\n"),
        ("metainfo.xml", "<component/>"),
        ("LICENSE-MIT", "MIT"),
        ("LICENSE-APACHE", "Apache"),
        ("service", "\u{7f}ELF"),
    ] {
        std::fs::write(d.join(f), t).unwrap();
    }
    let bin = d.join("service");
    (d, bin)
}

fn make(out: &Path, d: &Path, bin: &Path) -> (i32, String) {
    let (code, o, e) = cli(&[
        "package",
        "module",
        d.to_str().unwrap(),
        "--name",
        "recipe",
        "--pkg-version",
        "0.0.1",
        "--binary",
        bin.to_str().unwrap(),
        "--arch",
        "x86_64",
        "--out",
        out.to_str().unwrap(),
    ]);
    (code, format!("{o}{e}"))
}

const RPM: &str = "fs-module-recipe-0.0.1-1.x86_64.rpm";

#[test]
fn the_host_line_is_written_once_and_becomes_the_requires() {
    if !have_rpm() {
        return;
    }
    for (tag, line, want) in [
        ("hn-short", ">= 0.2", "fs-object-host >= 0.2"),
        ("hn-long", ">= 0.2.1", "fs-object-host >= 0.2.1"),
    ] {
        let (d, bin) = module(tag, &format!(r#"{{"host":"{line}"}}"#));
        let out = scratch(&format!("{tag}-out"));
        let (code, msg) = make(&out, &d, &bin);
        assert_eq!(code, 0, "{tag}: {msg}");
        let req = rpm(&["-qpR"], &out.join(RPM));
        assert!(req.lines().any(|l| l == want), "{want}: {req}");
    }
}

#[test]
fn no_host_line_means_no_host_requires() {
    if !have_rpm() {
        return;
    }
    let (d, bin) = module("hn-none", "{}");
    let out = scratch("hn-none-out");
    assert_eq!(make(&out, &d, &bin).0, 0);
    let req = rpm(&["-qpR"], &out.join(RPM));
    assert!(!req.contains("fs-object-host"), "{req}");
}

#[test]
fn a_host_line_that_is_not_a_lower_bound_is_an_error_and_writes_no_rpm() {
    for (tag, line) in [
        ("hn-eq", r#""= 0.2""#),
        ("hn-max", r#""<= 0.2""#),
        ("hn-bare", r#""0.2""#),
        ("hn-word", r#"">= soon""#),
        ("hn-num", "2"),
        ("hn-four", r#"">= 1.2.3.4""#),
    ] {
        let (d, bin) = module(tag, &format!(r#"{{"host":{line}}}"#));
        let out = scratch(&format!("{tag}-out"));
        let (code, msg) = make(&out, &d, &bin);
        assert_ne!(code, 0, "{tag}: {msg}");
        assert!(msg.contains("host must say"), "{tag}: {msg}");
        assert!(!out.join(RPM).exists(), "{tag}");
    }
}
