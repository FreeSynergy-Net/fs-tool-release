//! Test-only features: every red and green case on small workspaces with a stub `fs-settings` and a stub `fs-module`.
//!
//! Pattern: none (test).

use std::path::{Path, PathBuf};

use fs_door_check::{check, features, Options, Report};

const ON: &str = r#"fs-settings = { path = "../fs-settings", features = ["conformance"] }"#;
const OFF: &str = r#"fs-settings = { path = "../fs-settings" }"#;
const OPT: &str = r#"fs-settings = { path = "../fs-settings", optional = true }"#;
const AS: &str = r#"s = { package = "fs-settings", path = "../fs-settings""#;

fn central() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/doors")
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, text).expect("write");
}

fn package(dir: &Path, name: &str, rest: &str) {
    let head = format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2021\"\n");
    write(
        &dir.join(name).join("Cargo.toml"),
        &format!("{head}{rest}\n"),
    );
    write(&dir.join(name).join("src/lib.rs"), "");
}

/// `ws/` with the given members and root extra; `fs-settings`, `fs-module` and `outside` (not a member) lie beside the members.
fn workspace(members: &[(&str, &str)], root: &str, outside: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let ws = dir.path().join("ws");
    let stub = "[features]\nconformance = []\n";
    package(&ws, "fs-settings", stub);
    // Neither feature forwards the other here, so each entry of the central list has to hold on its own.
    package(
        &ws,
        "fs-module",
        "[features]\nfake = []\nconformance = []\n",
    );
    package(
        dir.path(),
        "outside",
        &outside.replace("../fs-settings", "../ws/fs-settings"),
    );
    let mut names = vec!["\"fs-settings\"".to_owned(), "\"fs-module\"".to_owned()];
    for (name, rest) in members {
        package(&ws, name, rest);
        names.push(format!("\"{name}\""));
    }
    let head = format!(
        "[workspace]\nresolver = \"2\"\nmembers = [{}]\n",
        names.join(", ")
    );
    write(&ws.join("Cargo.toml"), &format!("{head}{root}\n"));
    dir
}

fn run(dir: &Path, conf: &Path) -> Result<Report, String> {
    features(&Options {
        root: dir.join("ws"),
        conf: conf.to_owned(),
        repo: "fixture".into(),
        packages: Vec::new(),
        locked: false,
    })
}

fn judged(members: &[(&str, &str)], root: &str, outside: &str) -> Report {
    let dir = workspace(members, root, outside);
    run(dir.path(), &central()).expect("runs")
}

fn red(case: &str, report: &Report, says: &str) {
    assert!(
        report
            .lines
            .iter()
            .any(|l| l.starts_with("doors RED: ") && l.contains(says)),
        "{case}: {:#?}",
        report.lines
    );
}

fn green(case: &str, report: &Report) {
    assert_eq!(report.red, 0, "{case}: {:#?}", report.lines);
}

#[test]
fn every_table_but_dev_is_red() {
    for (table, says) in [
        ("dependencies", "[dependencies]"),
        ("build-dependencies", "[build-dependencies]"),
        (
            "target.'cfg(windows)'.dependencies",
            "[target.'cfg(windows)'.dependencies]",
        ),
        (
            "target.'cfg(unix)'.build-dependencies",
            "[target.'cfg(unix)'.build-dependencies]",
        ),
    ] {
        let rest = format!("[{table}]\n{ON}");
        red(table, &judged(&[("a", &rest)], "", ""), says);
        let renamed = format!("[{table}]\n{AS}, features = [\"conformance\"] }}");
        red(table, &judged(&[("a", &renamed)], "", ""), says);
    }
}

#[test]
fn the_workspace_table_is_red_used_or_not() {
    let root = r#"[workspace.dependencies]
s = { package = "fs-settings", path = "fs-settings", features = ["conformance"] }"#;
    red(
        "unused",
        &judged(&[], root, ""),
        "[workspace.dependencies] s",
    );
    let dev = "[dev-dependencies]\ns = { workspace = true }";
    red(
        "dev user",
        &judged(&[("a", dev)], root, ""),
        "[workspace.dependencies] s",
    );
    let plain = "[workspace.dependencies]\nfs-settings = { path = \"fs-settings\" }";
    let added = "[dependencies]\nfs-settings = { workspace = true, features = [\"conformance\"] }";
    red(
        "added by member",
        &judged(&[("a", added)], plain, ""),
        "[dependencies]",
    );
}

#[test]
fn a_forwarding_feature_reached_from_default_is_red() {
    for (case, rest) in [
        ("direct", format!("[features]\ndefault = [\"fs-settings/conformance\"]\n[dependencies]\n{OFF}")),
        ("chain", format!("[features]\ndefault = [\"y\"]\ny = [\"x\"]\nx = [\"fs-settings/conformance\"]\n[dependencies]\n{OFF}")),
        ("weak", format!("[features]\ndefault = [\"fs-settings?/conformance\"]\n[dependencies]\n{OPT}")),
        ("renamed", format!("[features]\ndefault = [\"s/conformance\"]\n[dependencies]\n{AS} }}")),
    ] {
        red(case, &judged(&[("a", &rest)], "", ""), "`default` reaches");
    }
    let dir = workspace(&[], "", "");
    write(
        &dir.path().join("ws/fs-settings/Cargo.toml"),
        "[package]\nname = \"fs-settings\"\nversion = \"0.0.0\"\nedition = \"2021\"\n[features]\ndefault = [\"conformance\"]\nconformance = []\n",
    );
    red(
        "the crate itself",
        &run(dir.path(), &central()).expect("runs"),
        "`default` reaches",
    );
}

#[test]
fn enabling_a_forwarding_feature_falls_under_the_same_rule() {
    let forward = format!("[features]\nx = [\"fs-settings/conformance\"]\n[dependencies]\n{OFF}");
    let enable = "[dependencies]\na = { path = \"../a\", features = [\"x\"] }";
    red(
        "member",
        &judged(&[("a", &forward), ("b", enable)], "", ""),
        "package b",
    );
    let chained = "[features]\ndefault = [\"a/x\"]\n[dependencies]\na = { path = \"../a\" }";
    red(
        "by default",
        &judged(&[("a", &forward), ("b", chained)], "", ""),
        "package b",
    );
    let outside = "[dependencies]\noutside = { path = \"../../outside\", features = [\"x\"] }";
    let far = format!("[features]\nx = [\"fs-settings/conformance\"]\n[dependencies]\n{OFF}");
    red(
        "outside the workspace",
        &judged(&[("b", outside)], "", &far),
        "outside/x",
    );
    let hidden = "[features]\nx = [\"dep:fs-settings\"]\n[dependencies]\nfs-settings = { path = \"../fs-settings\", optional = true, features = [\"conformance\"] }";
    red(
        "optional dependency outside",
        &judged(&[("b", outside)], "", hidden),
        "outside/x",
    );
}

#[test]
fn dev_dependencies_and_unreached_forwarders_are_green() {
    for (case, rest) in [
        ("dev", format!("[dev-dependencies]\n{ON}")),
        ("target dev", format!("[target.'cfg(unix)'.dev-dependencies]\n{ON}")),
        ("renamed dev", format!("[dev-dependencies]\n{AS}, features = [\"conformance\"] }}")),
        ("forward", format!("[features]\ndefault = []\nx = [\"fs-settings/conformance\"]\n[dependencies]\n{OFF}")),
        ("weak forward", format!("[features]\nx = [\"fs-settings?/conformance\"]\n[dependencies]\n{OPT}")),
        ("renamed forward", format!("[features]\nx = [\"s/conformance\"]\n[dependencies]\n{AS} }}")),
        ("plain use", format!("[dependencies]\n{OFF}")),
    ] {
        green(case, &judged(&[("a", &rest)], "", ""));
    }
    let forward = format!("[features]\nx = [\"fs-settings/conformance\"]\n[dependencies]\n{OFF}");
    let dev = "[dev-dependencies]\na = { path = \"../a\", features = [\"x\"] }";
    green(
        "dev enables x",
        &judged(&[("a", &forward), ("b", dev)], "", ""),
    );
    let plain = "[workspace.dependencies]\nfs-settings = { path = \"fs-settings\" }";
    green("plain workspace entry", &judged(&[], plain, ""));
}

#[test]
fn unreadable_input_is_never_green() {
    let dir = workspace(&[], "", "");
    let conf = tempfile::tempdir().expect("conf");
    run(dir.path(), conf.path()).expect_err("no list");
    for text in [
        "",
        "feature = []\n",
        "[[feature]]\npackage = \"fs-settings\"\n",
        "nonsense",
    ] {
        write(&conf.path().join("features.toml"), text);
        run(dir.path(), conf.path()).expect_err(text);
    }
    write(&dir.path().join("ws/Cargo.toml"), "[workspace\n");
    run(dir.path(), &central()).expect_err("broken manifest");
}

#[test]
fn the_whole_gate_carries_the_finding() {
    let rest = format!("[dependencies]\n{ON}");
    let dir = workspace(&[("a", &rest)], "", "");
    let report = check(&Options {
        root: dir.path().join("ws"),
        conf: central(),
        repo: "fixture".into(),
        packages: vec!["a".into()],
        locked: false,
    })
    .expect("runs");
    red("whole gate", &report, "package a: [dependencies]");
}

#[test]
fn a_workspace_entry_without_default_features_counts_as_on() {
    let forwards =
        format!("[features]\ndefault = [\"fs-settings/conformance\"]\n[dependencies]\n{OFF}");
    let user = [("a", "[dev-dependencies]\noutside = { workspace = true }")];
    let on = "[workspace.dependencies]\noutside = { path = \"../outside\" }";
    red(
        "absent",
        &judged(&user, on, &forwards),
        "[workspace.dependencies] outside",
    );
    let off =
        "[workspace.dependencies]\noutside = { path = \"../outside\", default-features = false }";
    green("off", &judged(&user, off, &forwards));
}

#[test]
fn the_test_features_of_fs_module_are_for_dev_dependencies_only() {
    for feature in ["fake", "conformance"] {
        let on = format!("fs-module = {{ path = \"../fs-module\", features = [\"{feature}\"] }}");
        let says = format!("fs-module/{feature}");
        for table in ["dependencies", "build-dependencies"] {
            let rest = format!("[{table}]\n{on}");
            red(feature, &judged(&[("a", &rest)], "", ""), &says);
        }
        let dev = format!("[dev-dependencies]\n{on}");
        green(feature, &judged(&[("a", &dev)], "", ""));
    }
    let plain = "[dependencies]\nfs-module = { path = \"../fs-module\" }";
    green("reading half", &judged(&[("a", plain)], "", ""));
}

/// The manifest of fs-module 0.6.0: `fake` brings `conformance`, and the crate takes its own test half as a dev-dependency.
#[test]
fn the_shape_of_fs_module_itself_is_green() {
    let dir = workspace(&[], "", "");
    write(
        &dir.path().join("ws/fs-module/Cargo.toml"),
        "[package]\nname = \"fs-module\"\nversion = \"0.0.0\"\nedition = \"2021\"\n[features]\nconformance = []\nfake = [\"conformance\"]\n[dev-dependencies]\nfs-module = { path = \".\", features = [\"fake\"] }\n",
    );
    green("self", &run(dir.path(), &central()).expect("runs"));
}

/// A listed pair whose package is in the graph but has no such feature is a stale name: red, never a vacuous green (card of Advisor2, OS tree wave).
#[test]
fn a_listed_feature_that_the_package_does_not_have_is_a_stale_name_and_red() {
    let dir = workspace(&[], "", "");
    let conf = dir.path().join("conf");
    // `fs-module` of the fixture has `fake`, but not `renamed-away`
    write(
        &conf.join("features.toml"),
        "[[feature]]\npackage = \"fs-module\"\nfeature = \"renamed-away\"\nreason = \"x\"\n[[feature]]\npackage = \"fs-module\"\nfeature = \"fake\"\nreason = \"x\"\n",
    );
    let report = run(dir.path(), &conf).expect("runs");
    red("stale", &report, "fs-module/renamed-away");
    assert_eq!(report.red, 1, "{:#?}", report.lines);
    // a package that is not in this graph at all is another repo's package: not judged here
    write(
        &conf.join("features.toml"),
        "[[feature]]\npackage = \"fs-kernel-os\"\nfeature = \"fake\"\nreason = \"x\"\n",
    );
    green("not in the graph", &run(dir.path(), &conf).expect("runs"));
}
