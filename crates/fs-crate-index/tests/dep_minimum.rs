//! Pattern: Arrange-Act-Assert (the dependency-minimum guard: an own dependency whose asked minimum is not in the index yet refuses the entry).

use std::fs;
use std::path::{Path, PathBuf};

use fs_crate_index::dep_minimum::check_minimums;
use fs_crate_index::guard::index_file;

fn line(name: &str, vers: &str, yanked: bool, deps: &str) -> String {
    format!(
        r#"{{"name":"{name}","vers":"{vers}","deps":[{deps}],"cksum":"0000000000000000000000000000000000000000000000000000000000000000","features":{{}},"yanked":{yanked},"links":null,"v":1}}"#
    )
}

fn dep(name: &str, req: &str, kind: &str, registry: &str) -> String {
    format!(
        r#"{{"name":"{name}","req":"{req}","features":[],"optional":false,"default_features":true,"target":null,"kind":"{kind}","registry":{registry},"package":null}}"#
    )
}

fn store(name: &str, lines: &[(&str, &str, bool)]) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&d);
    let f = d.join(index_file("fs-kernel-interfaces"));
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    let text: String = lines
        .iter()
        .map(|(n, v, y)| line(n, v, *y, "") + "\n")
        .collect();
    fs::write(f, text).unwrap();
    d
}

fn pkg(deps: &str) -> reg_index::IndexPackage {
    serde_json::from_str(&line("fs-module-demo", "0.1.0", false, deps)).unwrap()
}

fn check(d: &Path, deps: &str) -> Result<(), String> {
    check_minimums(d, &pkg(deps)).map_err(|e| e.to_string())
}

#[test]
fn a_minimum_that_the_index_holds_is_fine_and_one_it_lacks_is_refused_with_the_versions_it_has() {
    let d = store("dep-min-a", &[("fs-kernel-interfaces", "0.8.5", false)]);
    assert!(check(&d, &dep("fs-kernel-interfaces", "^0.8.5", "normal", "null")).is_ok());
    let e = check(&d, &dep("fs-kernel-interfaces", "^0.8.6", "normal", "null")).unwrap_err();
    assert!(
        e.contains("fs-kernel-interfaces")
            && e.contains("^0.8.6")
            && e.contains("0.8.5")
            && e.contains("dependency-minimum"),
        "{e}"
    );
}

#[test]
fn a_higher_live_version_satisfies_the_minimum_and_a_yanked_one_does_not() {
    let d = store("dep-min-b", &[("fs-kernel-interfaces", "0.8.7", false)]);
    assert!(check(&d, &dep("fs-kernel-interfaces", "^0.8.6", "normal", "null")).is_ok());
    let y = store("dep-min-c", &[("fs-kernel-interfaces", "0.8.6", true)]);
    assert!(check(&y, &dep("fs-kernel-interfaces", "^0.8.6", "normal", "null")).is_err());
}

#[test]
fn a_dependency_that_is_not_in_the_index_at_all_is_refused() {
    let d = store("dep-min-d", &[]);
    let e = check(&d, &dep("fs-kernel-nothing", "^0.1.0", "build", "null")).unwrap_err();
    assert!(e.contains("none"), "{e}");
}

#[test]
fn a_dev_dependency_and_a_dependency_of_another_registry_are_not_asked() {
    let d = store("dep-min-e", &[]);
    assert!(check(&d, &dep("fs-kernel-nothing", "^9.0.0", "dev", "null")).is_ok());
    assert!(check(
        &d,
        &dep(
            "serde",
            "^1",
            "normal",
            r#""https://github.com/rust-lang/crates.io-index""#
        )
    )
    .is_ok());
}

#[test]
fn a_renamed_dependency_is_asked_by_its_real_crate_name() {
    let d = store("dep-min-f", &[("fs-kernel-interfaces", "0.8.5", false)]);
    let renamed = |req: &str| {
        format!(
            r#"{{"name":"fs-interfaces","req":"{req}","features":[],"optional":false,"default_features":true,"target":null,"kind":"normal","registry":null,"package":"fs-kernel-interfaces"}}"#
        )
    };
    assert!(
        check(&d, &renamed("^0.8.5")).is_ok(),
        "asked by the package name, which the index holds"
    );
    let e = check(&d, &renamed("^0.8.6")).unwrap_err();
    assert!(
        e.contains("fs-kernel-interfaces") && e.contains("0.8.5"),
        "{e}"
    );
}
