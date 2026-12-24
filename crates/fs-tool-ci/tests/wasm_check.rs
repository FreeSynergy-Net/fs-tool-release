//! Pattern: Arrange-Act-Assert (the wasm32 gate: data rules, the R7 scan, and the command over a scratch checkout with a fake cargo).
#![cfg(unix)] // the test runs a fake cargo script and sets file modes of a Unix system

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use fs_tool_ci::wasm_check::Data;

const GOOD: &str = "exception_ceiling = 1\npending_ceiling = 1\ntokens = [\"libc::\", \"std::process::\", \"/proc\", \"std::fs::\"]\n[[crate]]\nrepo = \"r\"\npackage = \"a\"\nreason = \"x\"\n[[crate]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"x\"\n[[exception]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"y\"\nowner = \"C1\"\nticket = \"t\"\n";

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
    run_full(root, repo, fail_for, data, &[])
}

fn run_with(root: &Path, repo: &str, data: &str, extra: &[&str]) -> i32 {
    run_full(root, repo, "none", data, extra)
}

fn run_full(root: &Path, repo: &str, fail_for: &str, data: &str, extra: &[&str]) -> i32 {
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
        .chain(extra.iter().map(ToString::to_string))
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

#[test]
fn w17_a_later_green_package_still_says_ok_and_a_gated_module_file_is_not_scanned() {
    let t = tempfile::tempdir().expect("tmp");
    package(
        t.path(),
        "a",
        "mod k;\n#[cfg(feature = \"kit\")]\nmod bad;\n",
    );
    fs::write(
        t.path().join("crates/a/src/bad.rs"),
        "fn f() { let _ = libc::getpid(); }\n",
    )
    .expect("bad");
    fs::write(t.path().join("crates/a/src/k.rs"), "pub fn g() {}\n").expect("k");
    package(t.path(), "b", "");
    let data = GOOD.replace("[[exception]]", "[[ignored]]");
    let _ = data;
    assert_eq!(
        run(t.path(), "r", "none", GOOD),
        0,
        "bad.rs is behind a feature gate, b is an exception"
    );
}

#[test]
fn w18_a_repo_name_that_is_no_repo_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "");
    package(t.path(), "b", "");
    let gh = t.path().join("fake-gh.sh");
    fs::write(
        &gh,
        "#!/bin/sh\nn=${3#*/}\ncase \"$n\" in r) echo r;; old) echo moved;; *) exit 1;; esac\n",
    )
    .expect("gh");
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("chmod");
    let good = run_with(
        t.path(),
        "r",
        GOOD,
        &["--check-names", "--gh", &gh.display().to_string()],
    );
    assert_eq!(good, 0);
    let bad = GOOD.replace(
        "repo = \"r\"\npackage = \"a\"",
        "repo = \"nope\"\npackage = \"a\"",
    );
    assert_eq!(
        run_with(
            t.path(),
            "r",
            &bad,
            &["--check-names", "--gh", &gh.display().to_string()]
        ),
        1
    );
}

#[test]
fn w21_a_default_feature_module_of_a_package_is_scanned() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "#[cfg(feature = \"std\")]\nmod clock;\n");
    fs::write(
        t.path().join("crates/a/src/clock.rs"),
        "pub fn n() { let _ = libc::getpid(); }\n",
    )
    .expect("clock");
    fs::write(
        t.path().join("crates/a/Cargo.toml"),
        "[package]\nname = \"a\"\n[features]\ndefault = [\"std\"]\nstd = []\n",
    )
    .expect("toml");
    package(t.path(), "b", "");
    assert_eq!(
        run(t.path(), "r", "none", GOOD),
        1,
        "the default module is scanned and red"
    );
}

#[test]
fn w24_a_renamed_repo_that_gh_follows_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "");
    package(t.path(), "b", "");
    let gh = t.path().join("fake-gh.sh");
    fs::write(
        &gh,
        "#!/bin/sh\nn=${3#*/}\ncase \"$n\" in r) echo r;; old) echo moved;; *) exit 1;; esac\n",
    )
    .expect("gh");
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("chmod");
    let renamed = GOOD.replacen(
        "repo = \"r\"\npackage = \"a\"",
        "repo = \"old\"\npackage = \"a\"",
        1,
    );
    assert_eq!(
        run_with(
            t.path(),
            "r",
            &renamed,
            &["--check-names", "--gh", &gh.display().to_string()]
        ),
        1
    );
}

#[test]
fn w25_a_pending_package_is_counted_not_checked_and_cannot_be_newly_pending() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "pub fn f() { let _ = libc::getpid(); }\n");
    package(t.path(), "b", "");
    let pending = GOOD.replacen(
        "package = \"a\"\nreason = \"x\"",
        "package = \"a\"\nreason = \"x\"\npending = \"dependency not in the index\"\npending_owner = \"C7\"",
        1,
    );
    assert_eq!(
        run(t.path(), "r", "a", &pending),
        0,
        "a is neither checked nor scanned"
    );
    let calls = fs::read_to_string(t.path().join("calls.txt")).unwrap_or_default();
    assert!(!calls.contains("-p a"));
    let newly = Data::parse(&pending).expect("pending");
    let base = Data::parse(GOOD).expect("base");
    assert!(newly
        .ratchet_against(&base)
        .expect_err("newly")
        .contains("newly pending"));
    assert!(
        base.ratchet_against(&newly).is_ok(),
        "checking a pending package again is allowed"
    );
    assert!(Data::parse(&pending.replace("dependency not in the index", " ")).is_err());
}

#[test]
fn w27_an_unparseable_package_manifest_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "pub fn f() {}\n");
    fs::write(
        t.path().join("crates/a/Cargo.toml"),
        "[package]\nname = \"a\"\n[features\n",
    )
    .expect("toml");
    package(t.path(), "b", "");
    assert_eq!(run(t.path(), "r", "none", GOOD), 1);
}
