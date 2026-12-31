//! Pattern: none (test). `repo-links`: the record rules (closed keys, plain names, a display that is no repo name), the scan (below the roots only, no link followed,
//! a bad record or a doubled name is a finding), the view folder rules and the checkout of a named repo in `patch-local`.

use fs_release_chain::patch_local::{find, find_linked};
use fs_release_chain::repo_links::{discover, linked_paths, parse_record, Record, Scan};
use fs_release_chain::repo_links_view::view;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn repo(root: &Path, dir: &str, name: &str, display: &str) {
    put(
        &root.join(dir).join(".fs/repo.toml"),
        &format!("name = \"{name}\"\ndisplay = \"{display}\"\n"),
    );
}

#[test]
fn a_record_has_closed_keys_and_plain_names() {
    assert_eq!(
        parse_record("name = \"fs-a\"\ndisplay = \"a\"\n"),
        Ok(Record {
            name: "fs-a".into(),
            display: "a".into()
        })
    );
    for bad in [
        "name = \"fs-a\"\ndisplay = \"a\"\nrelax = true\n",
        "name = \"fs-a\"\n",
        "name = \"Fs A\"\ndisplay = \"a\"\n",
        "name = \"fs-a\"\ndisplay = \"fs-a\"\n",
        "name = \"fs-a\"\ndisplay = \"A b\"\n",
    ] {
        assert!(parse_record(bad).is_err(), "{bad}");
    }
    let long = format!("name = \"fs-a\"\ndisplay = \"{}\"\n", "x".repeat(65));
    assert!(parse_record(&long).is_err());
}

#[test]
fn the_scan_finds_records_below_the_roots_and_says_what_it_cannot_read() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    repo(&root, "fs-a", "fs-a", "a");
    repo(&root, "deep/fs-b", "fs-b", "b");
    put(&root.join("fs-bad/.fs/repo.toml"), "name = 1\n");
    put(&root.join("fs-none/Cargo.toml"), "");
    repo(&root, ".hidden/fs-h", "fs-h", "h");
    repo(&root, "target/fs-t", "fs-t", "t");
    let scan = discover(&[root.clone()], 3);
    let mut names: Vec<&str> = scan.repos.iter().map(|f| f.record.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["fs-a", "fs-b"]);
    assert_eq!(scan.repos.len(), 2, "hidden and target folders are skipped");
    assert_eq!(scan.findings.len(), 1, "{:?}", scan.findings);
    assert!(scan.findings[0].contains("fs-bad"), "{:?}", scan.findings);
    // too deep: not found
    assert_eq!(discover(&[root], 1).repos.len(), 1);
}

#[cfg(unix)]
#[test]
fn the_scan_follows_no_link() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    let outside = t.path().join("outside");
    repo(&outside, "fs-out", "fs-out", "out");
    fs::create_dir_all(&root).unwrap();
    std::os::unix::fs::symlink(outside.join("fs-out"), root.join("fs-link")).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("dir-link")).unwrap();
    assert_eq!(discover(&[root], 3), Scan::default());
}

#[test]
fn a_doubled_name_or_display_is_a_finding_and_not_linked() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    repo(&root, "one/fs-a", "fs-a", "a");
    repo(&root, "two/fs-a", "fs-a", "a");
    repo(&root, "fs-c", "fs-c", "shared");
    repo(&root, "fs-d", "fs-d", "shared");
    repo(&root, "fs-e", "fs-e", "fs-c");
    repo(&root, "fs-ok", "fs-ok", "fine");
    let scan = discover(&[root], 3);
    let names: Vec<&str> = scan.repos.iter().map(|f| f.record.name.as_str()).collect();
    assert_eq!(names, ["fs-ok"], "{:?}", scan.findings);
    assert_eq!(scan.findings.len(), 5, "{:?}", scan.findings);
}

#[cfg(unix)]
#[test]
fn the_view_makes_links_keeps_foreign_files_and_removes_only_its_own_old_links() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    repo(&root, "fs-a", "fs-a", "a");
    repo(&root, "fs-b", "fs-b", "b");
    let folder = t.path().join("view");
    let both = discover(&[root.clone()], 3);
    let done = view(&both, &folder).unwrap();
    assert_eq!(done.linked.len(), 2);
    assert!(folder.join(".fs-repo-links").is_file());
    assert_eq!(
        fs::canonicalize(folder.join("a")).unwrap(),
        fs::canonicalize(root.join("fs-a")).unwrap()
    );
    put(&folder.join("note.txt"), "mine");
    fs::remove_dir_all(root.join("fs-b")).unwrap();
    let done = view(&discover(&[root.clone()], 3), &folder).unwrap();
    assert_eq!(done.removed, ["b"]);
    assert!(folder.join("note.txt").is_file());
    // a real folder where a link must stand: refused, nothing removed
    fs::remove_file(folder.join("a")).unwrap();
    fs::create_dir_all(folder.join("a")).unwrap();
    let err = view(&discover(&[root], 3), &folder).unwrap_err();
    assert!(err.contains("not a link"), "{err}");
    assert!(folder.join("a").is_dir());
}

#[cfg(unix)]
#[test]
fn the_view_folder_is_refused_in_a_git_work_tree_and_when_it_is_not_empty_and_not_its_own() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    repo(&root, "fs-a", "fs-a", "a");
    let scan = discover(&[root], 3);
    let git = t.path().join("repo");
    fs::create_dir_all(git.join(".git")).unwrap();
    let err = view(&scan, &git.join("links")).unwrap_err();
    assert!(err.contains("git work tree"), "{err}");
    let foreign = t.path().join("foreign");
    put(&foreign.join("data.txt"), "x");
    let err = view(&scan, &foreign).unwrap_err();
    assert!(err.contains("not a view folder"), "{err}");
    assert!(foreign.join("data.txt").is_file());
}

fn crate_in(dir: &Path, name: &str) {
    put(
        &dir.join("Cargo.toml"),
        &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
    );
}

#[test]
fn the_record_of_a_named_repo_decides_only_for_its_own_crates() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path();
    for clone in ["one", "two"] {
        crate_in(&base.join(clone).join("fs-thing"), "fs-thing");
        crate_in(&base.join(clone).join("fs-other"), "fs-other");
    }
    repo(base, "one/fs-thing", "fs-thing", "thing");
    let wanted: BTreeSet<String> = ["fs-thing", "fs-other"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let roots = [base.to_path_buf()];
    assert_eq!(
        find(&wanted, &roots, 3).ambiguous.len(),
        2,
        "without records both are ambiguous"
    );
    let linked: BTreeMap<String, PathBuf> = linked_paths(&discover(&roots, 3));
    assert_eq!(linked.len(), 1);
    let found = find_linked(&wanted, &roots, 3, &linked);
    assert_eq!(
        found.patched.get("fs-thing"),
        Some(&base.join("one/fs-thing"))
    );
    assert_eq!(
        found.ambiguous.len(),
        1,
        "fs-other has no record and stays ambiguous"
    );
    assert_eq!(found.ambiguous[0].0, "fs-other");
}
