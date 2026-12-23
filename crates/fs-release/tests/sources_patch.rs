//! Pattern: none (test). Gate 3 `check-sources`: no committed `[patch]`, `[replace]`, `paths` or `path =` onto a neighbour repo; every mutant is red. Plus the command: modes and exit codes.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use fs_release::cli::main_with;
use fs_release::sources::{Gate, Kind};
use support::sources::{manifest, of, tree};

fn patch(files: &[(&str, &str)]) -> usize {
    of(files, Kind::Program, Gate::Patch).len()
}

#[test]
fn a_path_inside_the_checkout_and_a_foreign_patch_are_green() {
    let ws = "[workspace]\nmembers = [\"crates/a\", \"crates/b\"]\n";
    let b = manifest("[dependencies]\na = { path = \"../a\", version = \"0.1\" }");
    assert_eq!(patch(&[("Cargo.toml", ws), ("crates/b/Cargo.toml", &b)]), 0);
    let foreign = manifest("[patch.crates-io]\nfoo = { git = \"https://github.com/other/foo\" }");
    assert_eq!(patch(&[("Cargo.toml", &foreign)]), 0);
}

#[test]
fn mutant_a_path_to_a_neighbour_repo_is_red() {
    let m = manifest("[dependencies]\nfs-types = { path = \"../fs-types/crates/fs-types\" }");
    assert_eq!(patch(&[("Cargo.toml", &m)]), 1);
    let deep = manifest("[dev-dependencies]\nfs-types = { path = \"../../../fs-types\" }");
    assert_eq!(patch(&[("crates/a/Cargo.toml", &deep)]), 1);
}

#[test]
fn mutant_a_patch_of_the_registry_or_of_an_own_crate_is_red() {
    let r = manifest("[patch.freesynergy]\nfs-types = { path = \"vendor/fs-types\" }");
    assert_eq!(patch(&[("Cargo.toml", &r)]), 1);
    let own = manifest("[patch.crates-io]\nfs-objects = { git = \"https://github.com/FreeSynergy-Net/fs-objects\" }");
    assert_eq!(patch(&[("Cargo.toml", &own)]), 1);
    let url = manifest(
        "[patch.'https://github.com/FreeSynergy-Net/fs-types']\nfs-types = { path = \"x\" }",
    );
    assert_eq!(patch(&[("Cargo.toml", &url)]), 1);
}

#[test]
fn mutant_a_replace_is_red() {
    let m = manifest(
        "[replace]\n\"fs-types:0.1.0\" = { git = \"https://github.com/FreeSynergy-Net/fs-types\" }",
    );
    assert_eq!(patch(&[("Cargo.toml", &m)]), 1);
}

#[test]
fn mutant_the_cargo_config_with_a_patch_or_paths_is_red() {
    let p = "[patch.freesynergy]\nfs-types = { path = \"../fs-types\" }\n";
    assert_eq!(patch(&[(".cargo/config.toml", p)]), 1);
    assert_eq!(
        patch(&[(".cargo/config", "paths = [\"../fs-types\"]\n")]),
        1
    );
    let ok = "[registries.freesynergy]\nindex = \"https://github.com/FreeSynergy-Net/fs-crates\"\n";
    assert_eq!(patch(&[(".cargo/config.toml", ok)]), 0);
}

#[test]
fn mutant_a_manifest_that_cannot_be_parsed_is_red() {
    assert_eq!(patch(&[("Cargo.toml", "[package\nname")]), 1);
}

fn cmd(dir: &std::path::Path, extra: &[&str]) -> i32 {
    let mut a: Vec<String> = vec![
        "fs-release".into(),
        "check-sources".into(),
        dir.display().to_string(),
    ];
    a.extend(extra.iter().map(|s| (*s).to_string()));
    main_with(a)
}

#[test]
fn the_command_warns_by_default_blocks_on_request_and_is_off_when_off() {
    let bad = manifest("[dependencies]\nfs-types = { path = \"../fs-types\" }");
    let d = tree(&[("Cargo.toml", &bad)]);
    assert_eq!(cmd(d.path(), &[]), 0, "default mode is warn: rc 0");
    assert_eq!(cmd(d.path(), &["--mode", "block"]), 1);
    assert_eq!(cmd(d.path(), &["--mode", "off"]), 0);
    // a library is also checked by gate 4 (`publish`), so the clean one carries the field and a target
    let body = "publish = [\"freesynergy\"]\n\n[dependencies]\nserde = \"1\"";
    let good = tree(&[("Cargo.toml", &manifest(body)), ("src/lib.rs", "")]);
    assert_eq!(cmd(good.path(), &["--mode", "block"]), 0);
}

#[test]
fn the_command_refuses_bad_input_with_rc_2() {
    let d = tree(&[("Cargo.toml", &manifest(""))]);
    assert_eq!(cmd(d.path(), &["--mode", "sharp"]), 2);
    assert_eq!(cmd(d.path(), &["--kind", "thing"]), 2);
    assert_eq!(cmd(&d.path().join("missing"), &[]), 2);
}
