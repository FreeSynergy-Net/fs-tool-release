//! Pattern: Arrange-Act-Assert (the wasm32 gate: data rules, the R7 scan, and the command over a scratch checkout with a fake cargo).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use fs_tool_ci::wasm_check::{os_hits, Data};

const GOOD: &str = "exception_ceiling = 1\n[[crate]]\nrepo = \"r\"\npackage = \"a\"\nreason = \"x\"\n[[crate]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"x\"\n[[exception]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"y\"\nowner = \"C1\"\nticket = \"t\"\n";

#[test]
fn w1_good_data_parses_and_knows_its_exception() {
    let d = Data::parse(GOOD).expect("parse");
    assert!(d.is_exception("r", "b"));
    assert!(!d.is_exception("r", "a"));
}

#[test]
fn w2_data_rules_refuse() {
    let no_owner = GOOD.replace("owner = \"C1\"", "owner = \" \"");
    assert!(Data::parse(&no_owner).is_err());
    let unlisted = GOOD.replace(
        "package = \"b\"\nreason = \"y\"",
        "package = \"zz\"\nreason = \"y\"",
    );
    assert!(Data::parse(&unlisted).is_err());
    let over = GOOD.replace("exception_ceiling = 1", "exception_ceiling = 0");
    assert!(Data::parse(&over).expect_err("ceiling").contains("ceiling"));
    let twice = format!("{GOOD}[[crate]]\nrepo = \"r\"\npackage = \"a\"\nreason = \"x\"\n");
    assert!(Data::parse(&twice).is_err());
}

#[test]
fn w3_the_real_data_file_is_valid() {
    Data::parse(include_str!("../../../data/wasm-crates.toml")).expect("real data");
}

#[test]
fn w4_scan_finds_a_token_and_skips_gated_items_and_comments() {
    let text = "use std::os::unix::io::RawFd;\n// libc::getpid in a comment\n#[cfg(unix)]\nfn f() {\n    let _ = libc::getpid();\n    if x {\n        rustix::foo();\n    }\n}\nfn g() { let _ = std::process::id(); }\n";
    let hits = os_hits(text);
    let lines: Vec<usize> = hits.iter().map(|h| h.0).collect();
    assert_eq!(lines, vec![1, 10], "{hits:?}");
}

#[test]
fn w5_a_negated_cfg_is_not_a_gate() {
    let hits = os_hits("#[cfg(not(unix))]\nfn f() { let _ = libc::getpid(); }\n");
    assert_eq!(hits.len(), 1);
}

fn package(root: &Path, name: &str, src: &str) {
    let dir = root.join("crates").join(name);
    fs::create_dir_all(dir.join("src")).expect("dir");
    fs::write(
        dir.join("Cargo.toml"),
        format!("[package]\nname = \"{name}\"\n"),
    )
    .expect("toml");
    fs::write(dir.join("src/lib.rs"), src).expect("lib");
}

fn fake_cargo(root: &Path, fail_for: &str) -> PathBuf {
    let p = root.join("fake-cargo.sh");
    fs::write(&p, format!("#!/bin/sh\necho \"$@\" >> \"{}/calls.txt\"\ncase \"$*\" in *\" {fail_for}\") exit 1;; esac\nexit 0\n", root.display())).expect("script");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).expect("chmod");
    p
}

fn run(root: &Path, repo: &str, fail_for: &str, data: &str) -> i32 {
    let data_file = root.join("data.toml");
    fs::write(&data_file, data).expect("data");
    let cargo = fake_cargo(root, fail_for);
    let args: Vec<String> = ["fs-ci", "wasm-check", "--repo", repo, "--dir"]
        .iter()
        .map(ToString::to_string)
        .chain([
            root.display().to_string(),
            "--cargo".into(),
            cargo.display().to_string(),
            "--data".into(),
            data_file.display().to_string(),
        ])
        .collect();
    fs_tool_ci::cli::main_with(args)
}

#[test]
fn w6_listed_ok_exception_skipped_other_repo_skipped() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "pub fn f() {}\n");
    package(t.path(), "b", "pub fn f() { let _ = libc::getpid(); }\n");
    assert_eq!(
        run(t.path(), "r", "none", GOOD),
        0,
        "b is an exception, a is clean"
    );
    let calls = fs::read_to_string(t.path().join("calls.txt")).expect("calls");
    assert!(calls.contains("check --locked --target wasm32-unknown-unknown -p a"));
    assert!(!calls.contains("-p b"), "an exception is not checked");
    assert_eq!(run(t.path(), "other", "none", GOOD), 0);
}

#[test]
fn w7_a_failing_check_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "pub fn f() {}\n");
    package(t.path(), "b", "");
    assert_eq!(run(t.path(), "r", "a", GOOD), 1);
}

#[test]
fn w8_an_os_token_in_a_listed_package_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(
        t.path(),
        "a",
        "pub fn f() { let _ = std::process::id(); }\n",
    );
    package(t.path(), "b", "");
    assert_eq!(run(t.path(), "r", "none", GOOD), 1);
}

#[test]
fn w9_a_listed_name_that_is_no_package_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "");
    assert_eq!(run(t.path(), "r", "none", GOOD), 1, "b is gone");
}

#[test]
fn w10_bad_data_is_rc_2() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "");
    assert_eq!(
        run(
            t.path(),
            "r",
            "none",
            "exception_ceiling = 0\n[[exception]]\n"
        ),
        2
    );
}
