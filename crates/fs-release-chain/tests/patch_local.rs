//! Pattern: none (test). `patch-local`: which `fs-*` crates a folder wants, where the neighbour checkouts hold them, what the written
//! cargo config says, and the refusals (output inside a git work tree, a crate in two checkouts, a missing neighbour).

use fs_release_chain::patch_local::{find, in_work_tree, render, wanted};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn package(dir: &Path, name: &str, deps: &str) {
    put(
        &dir.join("Cargo.toml"),
        &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n{deps}\n"),
    );
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn wanted_reads_dependencies_dev_build_and_workspace_tables_but_only_fs_names_and_not_its_own() {
    let t = tempfile::tempdir().unwrap();
    let repo = t.path().join("fs-thing");
    put(
        &repo.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n[workspace.dependencies]\nfs-core-value = \"0.1\"\nserde = \"1\"\n",
    );
    package(
        &repo.join("crates/fs-thing-a"),
        "fs-thing-a",
        "[dependencies]\nfs-core-time = \"0.3\"\nfs-thing-b = { path = \"../fs-thing-b\" }\nclap = \"4\"\n[dev-dependencies]\nfs-core-object = \"0.9\"\n[build-dependencies]\nfs-core-command = \"0.1\"\n",
    );
    package(&repo.join("crates/fs-thing-b"), "fs-thing-b", "");
    assert_eq!(
        wanted(&repo),
        names(&[
            "fs-core-command",
            "fs-core-object",
            "fs-core-time",
            "fs-core-value"
        ])
    );
}

#[test]
fn find_takes_a_crate_from_the_one_checkout_that_holds_it_and_names_the_missing_one() {
    let t = tempfile::tempdir().unwrap();
    package(&t.path().join("fs-core-time"), "fs-core-time", "");
    package(&t.path().join("deep/er/fs-core-value"), "fs-core-value", "");
    let found = find(
        &names(&["fs-core-time", "fs-core-value", "fs-core-nothing"]),
        &[t.path().to_path_buf()],
        1,
    );
    assert_eq!(
        found.patched.keys().map(String::as_str).collect::<Vec<_>>(),
        ["fs-core-time"]
    );
    // the second one is two levels down: out of the depth of 1, so it is missing, never found by a wider search
    assert_eq!(found.missing, ["fs-core-nothing", "fs-core-value"]);
    assert!(found.ambiguous.is_empty());
}

#[test]
fn find_looks_into_the_crates_folder_of_a_workspace() {
    let t = tempfile::tempdir().unwrap();
    put(
        &t.path().join("fs-core/Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n",
    );
    package(
        &t.path().join("fs-core/crates/fs-core-time"),
        "fs-core-time",
        "",
    );
    let found = find(&names(&["fs-core-time"]), &[t.path().to_path_buf()], 2);
    assert_eq!(
        found.patched["fs-core-time"],
        t.path().join("fs-core/crates/fs-core-time")
    );
}

#[test]
fn a_crate_in_two_checkouts_is_ambiguous_and_not_patched() {
    let t = tempfile::tempdir().unwrap();
    package(&t.path().join("a/fs-core-time"), "fs-core-time", "");
    package(&t.path().join("b/fs-core-time"), "fs-core-time", "");
    let found = find(&names(&["fs-core-time"]), &[t.path().to_path_buf()], 3);
    assert!(found.patched.is_empty());
    assert_eq!(found.ambiguous.len(), 1);
    assert_eq!(found.ambiguous[0].0, "fs-core-time");
    assert_eq!(found.ambiguous[0].1.len(), 2);
}

#[test]
fn target_and_hidden_folders_are_not_searched() {
    let t = tempfile::tempdir().unwrap();
    package(
        &t.path().join("target/debug/fs-core-time"),
        "fs-core-time",
        "",
    );
    package(&t.path().join(".git/x/fs-core-time"), "fs-core-time", "");
    let found = find(&names(&["fs-core-time"]), &[t.path().to_path_buf()], 4);
    assert_eq!(found.missing, ["fs-core-time"]);
}

#[test]
fn render_writes_one_patch_line_per_found_crate_and_nothing_for_the_rest() {
    let t = tempfile::tempdir().unwrap();
    package(&t.path().join("fs-core-time"), "fs-core-time", "");
    let found = find(
        &names(&["fs-core-time", "fs-core-value"]),
        &[t.path().to_path_buf()],
        1,
    );
    let text = render(&found);
    assert!(text.contains("[patch.freesynergy]\n"));
    assert!(text.contains(&format!(
        "fs-core-time = {{ path = \"{}\" }}\n",
        t.path().join("fs-core-time").display()
    )));
    assert!(!text.contains("fs-core-value"));
    let parsed: toml::Table = text.parse().unwrap();
    assert!(parsed["patch"]["freesynergy"]["fs-core-time"]["path"].is_str());
}

#[test]
fn a_path_inside_a_git_work_tree_is_refused_and_one_outside_is_not() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("repo/.git")).unwrap();
    fs::create_dir_all(t.path().join("repo/sub")).unwrap();
    assert!(in_work_tree(&t.path().join("repo/sub/out.toml")));
    assert!(in_work_tree(&t.path().join("repo/out.toml")));
    assert!(!in_work_tree(
        &PathBuf::from(t.path()).join("elsewhere/out.toml")
    ));
}
