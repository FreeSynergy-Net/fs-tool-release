//! Pattern: none (test). Gate 4 `check-sources`: every publishable package of the workspace has `publish = ["freesynergy"]`; the metadata is read as text (every mutant is red) and once by the real cargo on a fixture workspace.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::path::Path;

use fs_tool_ci::sources::publish_findings;
use support::sources::tree;

/// `cargo metadata` text with these packages `(name, publish json)`.
fn meta(pkgs: &[(&str, &str)]) -> String {
    let list: Vec<String> = pkgs
        .iter()
        .map(|(n, p)| format!("{{\"name\":\"{n}\",\"manifest_path\":\"/w/crates/{n}/Cargo.toml\",\"publish\":{p}}}"))
        .collect();
    format!("{{\"packages\":[{}]}}", list.join(","))
}

fn red(pkgs: &[(&str, &str)]) -> usize {
    publish_findings(&meta(pkgs), Path::new("/w")).len()
}

#[test]
fn the_registry_freesynergy_and_publish_false_are_green() {
    assert_eq!(red(&[("a", "[\"freesynergy\"]"), ("b", "[]")]), 0);
}

#[test]
fn mutant_no_field_is_red_and_names_package_manifest_and_line() {
    let f = publish_findings(&meta(&[("fs-components-words", "null")]), Path::new("/w"));
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].file, "crates/fs-components-words/Cargo.toml");
    assert!(
        f[0].message.contains("fs-components-words"),
        "{}",
        f[0].message
    );
    assert!(
        f[0].message.contains("publish = [\"freesynergy\"]"),
        "{}",
        f[0].message
    );
}

#[test]
fn mutant_another_registry_or_a_list_is_red() {
    assert_eq!(red(&[("a", "[\"crates-io\"]")]), 1);
    assert_eq!(red(&[("a", "[\"freesynergy\",\"crates-io\"]")]), 1);
}

#[test]
fn mutant_publish_false_is_not_asked_for() {
    assert_eq!(red(&[("a", "[]"), ("b", "[]")]), 0);
}

#[test]
fn only_the_bad_ones_are_named() {
    assert_eq!(
        red(&[("a", "[\"freesynergy\"]"), ("b", "null"), ("c", "null")]),
        2
    );
}

#[test]
fn metadata_that_cannot_be_read_is_red_never_green() {
    assert_eq!(publish_findings("not json", Path::new("/w")).len(), 1);
    assert_eq!(publish_findings("{}", Path::new("/w")).len(), 1);
}

#[test]
fn a_package_without_name_or_manifest_path_is_red_and_the_inherited_case_is_named() {
    let f = publish_findings("{\"packages\":[{\"publish\":null}]}", Path::new("/w"));
    assert_eq!(f.len(), 1, "never silently skipped");
    let g = publish_findings(&meta(&[("a", "null")]), Path::new("/w"));
    assert!(
        g[0].message.contains("[workspace.package]"),
        "{}",
        g[0].message
    );
}

fn manifest(name: &str, publish: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{publish}\n")
}

fn cmd(dir: &Path, extra: &[&str]) -> i32 {
    let mut a: Vec<String> = vec![
        "fs-release".into(),
        "check-sources".into(),
        dir.display().to_string(),
    ];
    a.extend(extra.iter().map(|s| (*s).to_string()));
    fs_tool_ci::cli::main_with(a)
}

#[test]
fn the_command_with_the_real_cargo_on_a_two_package_workspace() {
    let ws = "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n";
    let ok = "publish = [\"freesynergy\"]";
    let one_bad = tree(&[
        ("Cargo.toml", ws),
        ("a/Cargo.toml", &manifest("a", ok)),
        ("a/src/lib.rs", ""),
        ("b/Cargo.toml", &manifest("b", "")),
        ("b/src/lib.rs", ""),
    ]);
    assert_eq!(
        cmd(one_bad.path(), &["--mode", "block"]),
        1,
        "b has no field"
    );
    assert_eq!(cmd(one_bad.path(), &["--mode", "warn"]), 0);
    assert_eq!(cmd(one_bad.path(), &["--mode", "off"]), 0);
    assert_eq!(
        cmd(one_bad.path(), &["--mode", "block", "--kind", "program"]),
        0,
        "gate 4 is for a library"
    );
    let good = tree(&[
        ("Cargo.toml", ws),
        ("a/Cargo.toml", &manifest("a", ok)),
        ("a/src/lib.rs", ""),
        ("b/Cargo.toml", &manifest("b", "publish = false")),
        ("b/src/lib.rs", ""),
    ]);
    assert_eq!(cmd(good.path(), &["--mode", "block"]), 0);
}

#[test]
fn a_workspace_that_cargo_cannot_read_is_red() {
    let d = tree(&[("Cargo.toml", "[package\nname")]);
    assert_eq!(cmd(d.path(), &["--mode", "block"]), 1);
    let none = tree(&[("README.md", "x")]);
    assert_eq!(
        cmd(none.path(), &["--mode", "block"]),
        1,
        "no manifest: not evaluable"
    );
}

#[test]
fn a_sheet_module_without_cargo_toml_has_no_publish_field_to_check() {
    let sheet = tree(&[("commands.toml", ""), ("metainfo.xml", "<component/>")]);
    assert_eq!(
        cmd(sheet.path(), &["--mode", "block"]),
        0,
        "sheet module: no package"
    );
    // a commands.toml alone (old kind, no metainfo) or any other folder without a manifest stays not evaluable
    let old_kind = tree(&[("commands.toml", "")]);
    assert_eq!(cmd(old_kind.path(), &["--mode", "block"]), 1);
    // a root Cargo.toml next to the sheet files is a carrier crate: it is checked as always
    let carrier = tree(&[
        ("commands.toml", ""),
        ("metainfo.xml", "<component/>"),
        ("Cargo.toml", &manifest("c", "")),
        ("src/lib.rs", ""),
    ]);
    assert_eq!(
        cmd(carrier.path(), &["--mode", "block"]),
        1,
        "no publish field on the carrier"
    );
    // a crate BELOW the root keeps the folder under the gate: no `publish` there is red, as before the sheet shortcut
    let nested = tree(&[
        ("commands.toml", ""),
        ("metainfo.xml", "<component/>"),
        ("crates/x/Cargo.toml", &manifest("x", "")),
        ("crates/x/src/lib.rs", ""),
    ]);
    assert_eq!(
        cmd(nested.path(), &["--mode", "block"]),
        1,
        "a nested crate without publish"
    );
}
