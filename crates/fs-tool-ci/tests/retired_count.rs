//! Pattern: Arrange-Act-Assert (the count of retired crate names: the pure scan over fixtures, and the command over real git repos with an origin
//! in a scratch folder; the live state is `origin/main` after a fetch, never the work tree).

use std::collections::BTreeSet;

use fs_tool_ci::retired_count::{scan_repo, HitKind};

fn old() -> BTreeSet<String> {
    BTreeSet::from(["fs-types".to_string(), "fs-records".to_string()])
}

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn c1_a_dependency_key_and_a_package_rename_both_count_as_consumers() {
    let manifest = "[package]\nname = \"x\"\n[dependencies]\nfs-types = \"0.1\"\nother = { package = \"fs-records\", version = \"1\" }\nfine = { package = \"fs-kernel-types\", version = \"1\" }\n[dev-dependencies]\nfs-types = { path = \"../t\" }\n";
    let hits = scan_repo(&[file("crates/x/Cargo.toml", manifest)], &old()).expect("scan");
    let names: Vec<_> = hits.iter().map(|h| (h.name.as_str(), h.kind)).collect();
    assert_eq!(
        names,
        vec![
            ("fs-records", HitKind::Consumer),
            ("fs-types", HitKind::Consumer)
        ]
    );
}

#[test]
fn c2_workspace_and_target_dependencies_count_too() {
    let manifest = "[workspace.dependencies]\nfs-types = \"0.1\"\n[target.'cfg(unix)'.dependencies]\nfs-records = \"0.1\"\n";
    let hits = scan_repo(&[file("Cargo.toml", manifest)], &old()).expect("scan");
    assert_eq!(hits.len(), 2);
}

#[test]
fn c2b_patch_and_replace_entries_count_too() {
    let manifest = "[patch.crates-io]\nfs-types = { path = \"../t\" }\n[patch.'https://example.org/x']\nother = { package = \"fs-records\", path = \"../r\" }\n[replace]\n\"fs-types:0.1.11\" = { path = \"../t\" }\n";
    let hits = scan_repo(&[file("Cargo.toml", manifest)], &old()).expect("scan");
    assert_eq!(hits.len(), 2, "{hits:?}");
}

#[test]
fn c3_a_package_with_an_old_name_in_its_home_repo_is_a_pointer_folder() {
    let hits = scan_repo(
        &[file(
            "crates/pointers/fs-types/Cargo.toml",
            "[package]\nname = \"fs-types\"\n",
        )],
        &old(),
    )
    .expect("scan");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].kind, HitKind::PointerFolder);
}

#[test]
fn c4_a_lock_separates_a_registry_package_from_a_member_of_the_repo() {
    let lock = "[[package]]\nname = \"fs-types\"\nversion = \"0.1.11\"\nsource = \"registry+https://x\"\n[[package]]\nname = \"fs-records\"\nversion = \"0.1.11\"\n[[package]]\nname = \"fs-kernel-types\"\nversion = \"0.2.5\"\nsource = \"registry+https://x\"\n";
    let hits = scan_repo(&[file("fuzz/Cargo.lock", lock)], &old()).expect("scan");
    let kinds: Vec<_> = hits.iter().map(|h| (h.name.as_str(), h.kind)).collect();
    assert_eq!(
        kinds,
        vec![
            ("fs-records", HitKind::PointerFolder),
            ("fs-types", HitKind::Consumer)
        ]
    );
}

#[test]
fn c5_a_broken_file_is_an_error_never_a_clean_repo() {
    assert!(scan_repo(&[file("Cargo.toml", "this is [ not toml")], &old()).is_err());
    assert!(scan_repo(&[file("sub/Cargo.lock", "= =")], &old()).is_err());
}

#[test]
fn c6_other_files_are_not_read() {
    let files = [
        file("README.md", "fs-types"),
        file("notes/Cargo.txt", "fs-types = 1"),
    ];
    let hits = scan_repo(&files, &old()).expect("scan");
    assert_eq!(hits.len(), 0, "{hits:?}");
}
