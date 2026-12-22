//! Module data mode, HYBRID repo (a module with natives): the sheet lives in `sheet/`, Cargo crates stand beside it; the catalog is generated from `sheet/`; red are code or a Cargo file inside `sheet/` and a committed generated catalog anywhere.
mod common;
use common::{cli, scratch};
use std::path::PathBuf;

const SHEET: &str = "module = \"demo\"\ncontract = \"demo\"\ncontract_version = \"0.1.0\"\nscope = \"own-contract\"\nform_source_level = 2\nprovides = []\ncommands = []\n";
const META: &str = "<component><releases><release version=\"0.1.0\"/></releases></component>";

fn hybrid(name: &str) -> PathBuf {
    let d = scratch(name);
    std::fs::create_dir_all(d.join("sheet")).unwrap();
    std::fs::create_dir_all(d.join("crates/fs-demo/src")).unwrap();
    for (f, t) in [
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/fs-demo\"]\n",
        ),
        (
            "crates/fs-demo/Cargo.toml",
            "[package]\nname = \"fs-demo\"\n",
        ),
        ("crates/fs-demo/src/lib.rs", "//! natives\n"),
        ("sheet/commands.toml", SHEET),
        ("sheet/metainfo.xml", META),
    ] {
        std::fs::write(d.join(f), t).unwrap();
    }
    d
}

fn run(d: &std::path::Path, args: &[&str]) -> (i32, String) {
    let mut a: Vec<&str> = vec!["commands"];
    a.extend_from_slice(args);
    a.push(d.to_str().unwrap());
    let (code, o, e) = cli(&a);
    (code, format!("{o}{e}"))
}

#[test]
fn a_hybrid_repo_is_answered_and_checked_as_a_sheet_beside_its_crates() {
    let d = hybrid("hybrid-ok");
    let (code, out) = run(&d, &["--hybrid"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("\"hybrid\":true") && out.contains("\"version\":\"0.1.0\""),
        "{out}"
    );
    // the pure-sheet answer stays false: the Cargo gates of a hybrid repo run
    assert_eq!(run(&d, &["--sheet"]).0, 1);
    assert_eq!(run(&d, &["--check"]).0, 0, "{}", run(&d, &["--check"]).1);
}

#[test]
fn code_or_cargo_inside_sheet_and_a_committed_catalog_anywhere_are_red() {
    for bad in [
        "sheet/x.rs",
        "sheet/Cargo.toml",
        "crates/fs-demo/catalog/commands.json",
        "catalog/commands.json",
    ] {
        let d = hybrid("hybrid-bad");
        let f = d.join(bad);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, "x").unwrap();
        let (code, out) = run(
            &d,
            if bad.starts_with("sheet/") {
                &["--hybrid"]
            } else {
                &["--check"]
            },
        );
        assert_ne!(code, 0, "{bad}: {out}");
        std::fs::remove_dir_all(&d).ok();
    }
}

#[test]
fn a_cargo_file_inside_sheet_is_named_as_such_on_the_check_path() {
    let d = hybrid("hybrid-cargo-in-sheet");
    std::fs::write(d.join("sheet/Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    let (code, out) = run(&d, &["--check"]);
    assert_ne!(code, 0, "{out}");
    assert!(
        out.contains("Cargo file or Rust source inside sheet/"),
        "{out}"
    );
}

#[test]
fn a_pure_sheet_or_a_plain_crate_is_no_hybrid() {
    let d = scratch("hybrid-none");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    assert_eq!(run(&d, &["--hybrid"]).0, 1);
}
