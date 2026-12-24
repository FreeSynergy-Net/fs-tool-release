//! Pattern: Arrange-Act-Assert (kit rows: a sheet+natives conversion head may bring a natives manifest and a growing lock when it
//! stays inside the registry and deletes the old service crate in the same head; anything else stays a pin).

use fs_release_chain::frozen_conversion::{RegistryIndex, CRATES_IO, OUR_REGISTRY};
use fs_release_chain::frozen_repos::{
    refusals, refusals_indexed, FileChange, FrozenRepo, Head, Reason,
};

const CONVERTED: Head = Head {
    sheet: true,
    manifest_left: true,
    lock_left: true,
};

/// A registry that knows `fs-kernel-types 0.1.12` with the checksum `aa`; any other crate is unknown, `broken` cannot be asked.
struct Index {
    broken: bool,
}

impl RegistryIndex for Index {
    fn checksum(&self, name: &str, version: &str) -> Result<Option<String>, String> {
        if self.broken {
            return Err("gh is down".into());
        }
        Ok((name == "fs-kernel-types" && version == "0.1.12").then(|| "aa".to_string()))
    }
}

fn entry() -> FrozenRepo {
    FrozenRepo {
        name: "fs-module-demo".into(),
        class: "sheet+natives".into(),
        since: "2026-12-24".into(),
        value_switches: Vec::new(),
    }
}

fn change(path: &str, old: Option<&str>, new: Option<&str>) -> FileChange {
    FileChange {
        path: path.into(),
        old: old.map(str::to_string),
        new: new.map(str::to_string),
    }
}

fn manifest(extra: &str) -> String {
    format!("[package]\nname = \"fs-demo-natives\"\nversion = \"0.1.0\"\n\n[dependencies]\nfs-kernel-types = {{ version = \"0.1.12\", registry = \"freesynergy\" }}\n{extra}")
}

fn lock(our_sum: &str, source_of_extra: &str) -> String {
    format!(
        "[[package]]\nname = \"fs-demo-natives\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"fs-kernel-types\"\nversion = \"0.1.12\"\nsource = \"{OUR_REGISTRY}\"\nchecksum = \"{our_sum}\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"{source_of_extra}\"\nchecksum = \"bb\"\n"
    )
}

const OLD_CARGO: &str = "[package]\nname = \"fs-demo-service\"\nversion = \"0.1.0\"\n";

/// The conversion head: old service crate deleted, natives manifest and lock added, sheet kept (the head tree says so).
fn conversion(manifest_text: &str, lock_text: &str) -> Vec<FileChange> {
    vec![
        change("crates/fs-demo-service/Cargo.toml", Some(OLD_CARGO), None),
        change(
            "crates/fs-demo-natives/Cargo.toml",
            None,
            Some(manifest_text),
        ),
        change("Cargo.lock", Some("version = 4\n"), Some(lock_text)),
    ]
}

/// A lock outside the registry makes the whole head a pin: the lock AND the new manifest (nothing of it is excused).
fn assert_lock_pin(r: &[Reason], case: &str) {
    assert!(
        r.contains(&Reason::Pin("Cargo.lock".into())),
        "{case}: {r:?}"
    );
    assert!(
        r.contains(&Reason::Pin("crates/fs-demo-natives/Cargo.toml".into())),
        "{r:?}"
    );
}

fn ask(changes: &[FileChange], broken: bool) -> Vec<Reason> {
    refusals_indexed(&entry(), changes, CONVERTED, Some(&Index { broken }))
}

#[test]
fn a_conversion_inside_the_registry_lands_with_a_new_natives_manifest_and_a_growing_lock() {
    let c = conversion(&manifest(""), &lock("aa", CRATES_IO));
    assert_eq!(ask(&c, false), []);
}

#[test]
fn without_the_index_nothing_is_excused() {
    let c = conversion(&manifest(""), &lock("aa", CRATES_IO));
    let r = refusals(&entry(), &c, CONVERTED);
    assert!(r.contains(&Reason::Pin("Cargo.lock".into())), "{r:?}");
}

#[test]
fn natives_without_the_delete_of_the_old_service_crate_stay_a_pin() {
    let c = vec![
        change(
            "crates/fs-demo-natives/Cargo.toml",
            None,
            Some(&manifest("")),
        ),
        change(
            "Cargo.lock",
            Some("version = 4\n"),
            Some(&lock("aa", CRATES_IO)),
        ),
    ];
    let r = ask(&c, false);
    assert!(r.contains(&Reason::Pin("Cargo.lock".into())), "{r:?}");
}

#[test]
fn a_package_of_our_registry_with_another_checksum_is_a_pin() {
    let c = conversion(&manifest(""), &lock("zz", CRATES_IO));
    assert_lock_pin(&ask(&c, false), "this lock");
}

#[test]
fn a_version_the_index_does_not_know_is_a_pin() {
    let l = lock("aa", CRATES_IO).replace("0.1.12", "9.9.9");
    let c = conversion(&manifest("").replace("0.1.12", "9.9.9"), &l);
    assert_lock_pin(&ask(&c, false), "this lock");
}

#[test]
fn a_foreign_or_git_source_in_the_lock_is_a_pin() {
    for source in [
        "git+https://example.org/x",
        "registry+https://example.org/index",
    ] {
        let c = conversion(&manifest(""), &lock("aa", source));
        assert_lock_pin(&ask(&c, false), source);
    }
}

#[test]
fn a_crates_io_package_without_a_checksum_is_a_pin() {
    let l = lock("aa", CRATES_IO).replace("checksum = \"bb\"\n", "");
    assert_lock_pin(&ask(&conversion(&manifest(""), &l), false), "no checksum");
}

#[test]
fn a_git_dependency_a_patch_a_foreign_registry_or_a_build_key_in_the_new_manifest_is_a_pin() {
    let bad = [
        "serde = { git = \"https://example.org/serde\" }\n",
        "serde = { version = \"1\", registry = \"other\" }\n",
        "\n[patch.crates-io]\nserde = { path = \"x\" }\n",
    ];
    for extra in bad {
        let c = conversion(&manifest(extra), &lock("aa", CRATES_IO));
        let r = ask(&c, false);
        assert!(
            r.contains(&Reason::Pin("crates/fs-demo-natives/Cargo.toml".into())),
            "{extra}: {r:?}"
        );
    }
    let build = manifest("").replace(
        "version = \"0.1.0\"\n",
        "version = \"0.1.0\"\nbuild = \"build.rs\"\n",
    );
    let r = ask(&conversion(&build, &lock("aa", CRATES_IO)), false);
    assert!(
        r.contains(&Reason::Pin("crates/fs-demo-natives/Cargo.toml".into())),
        "{r:?}"
    );
}

#[test]
fn a_path_dependency_inside_the_repo_lands_and_one_that_leaves_it_is_a_pin() {
    let inside = manifest("fs-demo-data = { path = \"../fs-demo-data\" }\n");
    assert_eq!(ask(&conversion(&inside, &lock("aa", CRATES_IO)), false), []);
    for outside in ["../../../other", "/etc/x", "../../.."] {
        let m = manifest(&format!("x = {{ path = \"{outside}\" }}\n"));
        let r = ask(&conversion(&m, &lock("aa", CRATES_IO)), false);
        assert!(
            r.contains(&Reason::Pin("crates/fs-demo-natives/Cargo.toml".into())),
            "{outside}: {r:?}"
        );
    }
}

#[test]
fn a_new_build_script_makes_the_conversion_a_pin() {
    let mut c = conversion(&manifest(""), &lock("aa", CRATES_IO));
    c.push(change(
        "crates/fs-demo-natives/build.rs",
        None,
        Some("fn main() {}\n"),
    ));
    let r = ask(&c, false);
    assert!(!r.is_empty(), "a new build.rs must not pass");
}

#[test]
fn an_index_that_cannot_be_asked_fails_closed() {
    let c = conversion(&manifest(""), &lock("aa", CRATES_IO));
    let r = ask(&c, true);
    assert!(matches!(r.first(), Some(Reason::Unreadable(_))), "{r:?}");
}

#[test]
fn a_cargo_config_stays_a_pin_in_a_conversion() {
    let mut c = conversion(&manifest(""), &lock("aa", CRATES_IO));
    c.push(change(".cargo/config.toml", None, Some("[patch.x]\n")));
    assert!(ask(&c, false).contains(&Reason::Pin(".cargo/config.toml".into())));
}

#[test]
fn a_package_without_a_source_that_no_manifest_of_the_repo_names_is_a_pin() {
    let l = format!(
        "{}\n[[package]]\nname = \"foreign\"\nversion = \"1.0.0\"\n",
        lock("aa", CRATES_IO)
    );
    let r = ask(&conversion(&manifest(""), &l), false);
    assert!(r.contains(&Reason::Pin("Cargo.lock".into())), "{r:?}");
}

#[test]
fn a_lock_below_the_root_is_a_second_workspace_and_a_pin() {
    let mut c = conversion(&manifest(""), &lock("aa", CRATES_IO));
    c.push(change(
        "tools/Cargo.lock",
        None,
        Some(&lock("aa", CRATES_IO)),
    ));
    let r = ask(&c, false);
    assert!(r.contains(&Reason::Pin("Cargo.lock".into())), "{r:?}");
}

#[test]
fn a_changed_build_script_is_a_pin_too() {
    let mut c = conversion(&manifest(""), &lock("aa", CRATES_IO));
    c.push(change(
        "crates/fs-demo-natives/build.rs",
        Some("fn main() {}\n"),
        Some("fn main() { println!(\"x\"); }\n"),
    ));
    let r = ask(&c, false);
    assert!(!r.is_empty(), "a changed build.rs must not pass");
}

#[test]
fn only_the_registry_named_freesynergy_is_ours() {
    for (value, lands) in [("freesynergy", true), ("other", false)] {
        let m = manifest(&format!(
            "x = {{ version = \"1\", registry = \"{value}\" }}\n"
        ));
        let r = ask(&conversion(&m, &lock("aa", CRATES_IO)), false);
        assert_eq!(r.is_empty(), lands, "{value}: {r:?}");
    }
}

#[test]
fn a_foreign_crate_copied_in_with_its_own_manifest_is_a_pin_and_a_new_fs_crate_is_excused() {
    let serde_manifest = "[package]\nname = \"serde\"\nversion = \"1.0.0\"\n";
    let l = format!(
        "{}\n[[package]]\nname = \"fs-demo-more\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\n",
        lock("aa", CRATES_IO)
    );
    let mut c = conversion(&manifest(""), &l);
    c.push(change(
        "crates/fs-demo-more/Cargo.toml",
        None,
        Some("[package]\nname = \"fs-demo-more\"\nversion = \"0.1.0\"\n"),
    ));
    let r = ask(&c, false);
    assert!(
        r.contains(&Reason::Pin("Cargo.lock".into())),
        "copied serde: {r:?}"
    );
    c.push(change(
        "crates/serde/Cargo.toml",
        None,
        Some(serde_manifest),
    ));
    let r = ask(&c, false);
    assert!(
        r.contains(&Reason::Pin("Cargo.lock".into())),
        "copied serde with its manifest: {r:?}"
    );
    let ours = format!(
        "{}\n[[package]]\nname = \"fs-demo-more\"\nversion = \"0.1.0\"\n",
        lock("aa", CRATES_IO)
    );
    let mut c = conversion(&manifest(""), &ours);
    c.push(change(
        "crates/fs-demo-more/Cargo.toml",
        None,
        Some("[package]\nname = \"fs-demo-more\"\nversion = \"0.1.0\"\n"),
    ));
    assert_eq!(ask(&c, false), []);
}
