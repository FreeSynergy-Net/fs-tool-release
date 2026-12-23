//! Pattern: Arrange-Act-Assert (kit rows of the frozen module repos: no pin, no rename, no value switch; bug fixes and the conversion land).

use fs_release_chain::frozen_repos::{refusals, FileChange, FrozenRepo, FrozenRepos, Reason};

fn entry(switches: &[&str]) -> FrozenRepo {
    FrozenRepo {
        name: "fs-module-demo".into(),
        class: "sheet".into(),
        since: "2026-12-23".into(),
        value_switches: switches.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn change(path: &str, old: Option<&str>, new: Option<&str>) -> FileChange {
    FileChange {
        path: path.into(),
        old: old.map(str::to_string),
        new: new.map(str::to_string),
    }
}

const CARGO: &str = "[package]\nname = \"fs-demo-module\"\nversion = \"0.1.0\"\n\n[dependencies]\nfs-kernel-types = \"0.2.4\"\n";

#[test]
fn the_shipped_list_parses_and_names_the_converted_modules() {
    let list = FrozenRepos::shipped().expect("a sound list");
    for name in ["fs-module-movie", "fs-module-task", "fs-module-picture"] {
        assert!(list.find(name).is_some(), "{name}");
    }
    assert!(
        list.find("fs-module-vault").is_none(),
        "a NATIVE module is not frozen"
    );
}

#[test]
fn a_dependency_change_is_a_pin() {
    let new = CARGO.replace("0.2.4", "0.2.5");
    let why = refusals(
        &entry(&[]),
        &[change("Cargo.toml", Some(CARGO), Some(&new))],
    );
    assert_eq!(why, [Reason::Pin("Cargo.toml".into())]);
}

#[test]
fn a_lock_only_change_is_a_pin() {
    let why = refusals(&entry(&[]), &[change("Cargo.lock", Some("a"), Some("b"))]);
    assert_eq!(why, [Reason::Pin("Cargo.lock".into())]);
}

#[test]
fn a_patch_entry_is_a_pin() {
    let new = format!("{CARGO}\n[patch.crates-io]\nx = {{ path = \"../x\" }}\n");
    let why = refusals(
        &entry(&[]),
        &[change("Cargo.toml", Some(CARGO), Some(&new))],
    );
    assert_eq!(why, [Reason::Pin("Cargo.toml".into())]);
}

#[test]
fn a_package_name_change_is_a_rename() {
    let new = CARGO.replace("fs-demo-module", "fs-module-demo");
    let why = refusals(
        &entry(&[]),
        &[change("Cargo.toml", Some(CARGO), Some(&new))],
    );
    assert_eq!(why, [Reason::Rename("Cargo.toml".into())]);
}

#[test]
fn a_listed_value_switch_is_refused_and_an_unlisted_line_is_not() {
    let old = "page_size = 50\nrevision = 1\n";
    let why = refusals(
        &entry(&["data/settings.toml:page_size"]),
        &[change(
            "data/settings.toml",
            Some(old),
            Some("page_size = 100\nrevision = 1\n"),
        )],
    );
    assert_eq!(
        why,
        [Reason::ValueSwitch("data/settings.toml:page_size".into())]
    );
    let other = refusals(
        &entry(&["data/settings.toml:page_size"]),
        &[change(
            "data/settings.toml",
            Some(old),
            Some("page_size = 50\nrevision = 2\n"),
        )],
    );
    assert!(other.is_empty(), "{other:?}");
}

#[test]
fn bug_fixes_docs_and_kit_rows_land() {
    let why = refusals(
        &entry(&[]),
        &[
            change("src/lib.rs", Some("fn a() {}"), Some("fn a() { 1; }")),
            change("CHANGELOG.md", Some("# c"), Some("# c\n- fix")),
            change("tests/kit.rs", None, Some("#[test] fn t() {}")),
            change(
                "Cargo.toml",
                Some(CARGO),
                Some(&CARGO.replace("0.1.0", "0.1.1")),
            ),
        ],
    );
    assert!(
        why.is_empty(),
        "a version bump of the package alone is no pin: {why:?}"
    );
}

#[test]
fn the_conversion_lands_but_not_with_a_pin_elsewhere() {
    let conversion = [
        change("Cargo.toml", Some(CARGO), None),
        change("Cargo.lock", Some("lock"), None),
        change("crates/x/Cargo.toml", Some(CARGO), None),
        change("commands.toml", None, Some("module = \"demo\"\n")),
        change("metainfo.xml", None, Some("<component/>")),
    ];
    assert_eq!(refusals(&entry(&[]), &conversion), []);
    let mut with_pin = conversion.to_vec();
    with_pin.push(change(
        "tools/Cargo.toml",
        Some(CARGO),
        Some(&CARGO.replace("0.2.4", "0.2.5")),
    ));
    assert_eq!(
        refusals(&entry(&[]), &with_pin),
        [Reason::Pin("tools/Cargo.toml".into())]
    );
    // deleting a crate WITHOUT the sheet is no conversion
    let no_sheet = [change("Cargo.lock", Some("lock"), None)];
    assert_eq!(
        refusals(&entry(&[]), &no_sheet),
        [Reason::Pin("Cargo.lock".into())]
    );
}

#[test]
fn an_unreadable_manifest_fails_closed() {
    let why = refusals(
        &entry(&[]),
        &[change("Cargo.toml", Some(CARGO), Some("[package\nbroken"))],
    );
    assert_eq!(why, [Reason::Unreadable("Cargo.toml".into())]);
}

#[test]
fn cargo_config_and_toolchain_files_are_pins() {
    for path in [
        ".cargo/config.toml",
        ".cargo/config",
        "rust-toolchain.toml",
        "rust-toolchain",
        "crates/x/.cargo/config.toml",
    ] {
        let why = refusals(&entry(&[]), &[change(path, Some("a"), Some("b"))]);
        assert_eq!(why, [Reason::Pin(path.into())], "{path}");
    }
    assert_eq!(
        refusals(
            &entry(&[]),
            &[change("docs/config.toml", Some("a"), Some("b"))]
        ),
        []
    );
}

#[test]
fn the_repo_name_is_found_whatever_its_case() {
    let list = FrozenRepos::shipped().unwrap();
    assert!(list.find("FS-Module-Movie").is_some());
}

#[test]
fn a_lib_or_bin_name_change_is_a_rename_too() {
    let old = "[package]\nname = \"p\"\n[lib]\nname = \"a\"\n[[bin]]\nname = \"b\"\n";
    for new in [
        old.replace("\"a\"", "\"a2\""),
        old.replace("\"b\"", "\"b2\""),
    ] {
        assert_eq!(
            refusals(&entry(&[]), &[change("Cargo.toml", Some(old), Some(&new))]),
            [Reason::Rename("Cargo.toml".into())]
        );
    }
}
