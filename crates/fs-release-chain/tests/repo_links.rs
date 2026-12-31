//! Pattern: none (test). `repo-links`: the table rules (unique plain names, a display never equal to a repo name, a relative path), where an entry resolves, the view
//! folder rules (never in a git work tree, only empty or made by the command, only its own links removed) and the table path in `patch-local`.

use fs_release_chain::patch_local::{find, find_linked};
use fs_release_chain::repo_links::{linked_paths, parse, resolve, shipped, view, Entry, MARKER};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn entry(name: &str, display: &str, path: Option<&str>) -> Entry {
    Entry {
        name: name.to_owned(),
        display: display.to_owned(),
        path: path.map(PathBuf::from),
    }
}

fn faults(text: &str) -> String {
    parse(text).unwrap_err().join(" | ")
}

#[test]
fn the_shipped_table_is_clean_and_its_core_names_are_in_the_repo_graph() {
    let (entries, roots) = shipped().expect("the shipped table parses and passes every rule");
    assert!(!roots.is_empty());
    let graph = include_str!("../../../data/repo-graph.toml");
    for e in &entries {
        if e.name.starts_with("fs-core-") || e.name.starts_with("fs-engine-") {
            assert!(
                graph.contains(&format!("name = \"{}\"", e.name)),
                "{} is no repo of the repo graph",
                e.name
            );
        }
    }
}

#[test]
fn the_table_refuses_a_second_list_that_disagrees_with_itself() {
    let one = "[[repo]]\nname = \"fs-a\"\ndisplay = \"a\"\n";
    assert!(parse(one).is_ok());
    assert!(faults(&format!(
        "{one}[[repo]]\nname = \"fs-a\"\ndisplay = \"b\"\n"
    ))
    .contains("stands twice"));
    assert!(faults(&format!(
        "{one}[[repo]]\nname = \"fs-b\"\ndisplay = \"a\"\n"
    ))
    .contains("display a stands twice"));
    assert!(faults(&format!(
        "{one}[[repo]]\nname = \"fs-b\"\ndisplay = \"fs-a\"\n"
    ))
    .contains("equals the name of an entry"));
    assert!(faults("[[repo]]\nname = \"fs-a\"\ndisplay = \"A b\"\n").contains("not [a-z0-9-]"));
    assert!(faults(&format!(
        "[[repo]]\nname = \"fs-a\"\ndisplay = \"{}\"\n",
        "x".repeat(65)
    ))
    .contains("not [a-z0-9-]"));
    for bad in ["/etc", "../x", "a/../b", "a\\u0001b"] {
        let text = format!("[[repo]]\nname = \"fs-a\"\ndisplay = \"a\"\npath = \"{bad}\"\n");
        assert!(faults(&text).contains("relative"), "{bad}");
    }
}

#[test]
fn an_entry_resolves_below_a_root_only() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    put(&root.join("fs-a/Cargo.toml"), "");
    put(&root.join("deep/fs-b/Cargo.toml"), "");
    let outside = t.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, root.join("fs-escape")).unwrap();
    let roots = [root.clone()];
    assert_eq!(
        resolve(&entry("fs-a", "a", None), &roots),
        Some(fs::canonicalize(root.join("fs-a")).unwrap())
    );
    assert_eq!(
        resolve(&entry("fs-b", "b", Some("deep/fs-b")), &roots),
        Some(fs::canonicalize(root.join("deep/fs-b")).unwrap())
    );
    assert_eq!(resolve(&entry("fs-none", "none", None), &roots), None);
    #[cfg(unix)]
    assert_eq!(
        resolve(&entry("fs-escape", "escape", None), &roots),
        None,
        "a link inside a root that leads out of it is no checkout"
    );
}

#[cfg(unix)]
#[test]
fn the_view_makes_links_keeps_foreign_files_and_removes_only_its_own_old_links() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    put(&root.join("fs-a/Cargo.toml"), "");
    put(&root.join("fs-b/Cargo.toml"), "");
    let roots = [root.clone()];
    let folder = t.path().join("view");
    let both = [entry("fs-a", "a", None), entry("fs-b", "b", None)];
    let done = view(&both, &roots, &folder).unwrap();
    assert_eq!(done.linked.len(), 2);
    assert!(folder.join(MARKER).is_file());
    assert_eq!(
        fs::canonicalize(folder.join("a")).unwrap(),
        fs::canonicalize(root.join("fs-a")).unwrap()
    );
    // a run with fewer entries removes the link the table no longer names, nothing else
    put(&folder.join("note.txt"), "mine");
    let done = view(&both[..1], &roots, &folder).unwrap();
    assert_eq!(done.removed, ["b"]);
    assert!(folder.join("note.txt").is_file());
    assert!(fs::symlink_metadata(folder.join("b")).is_err());
    // a real folder where a link must stand: refused, nothing removed
    fs::create_dir_all(folder.join("c")).unwrap();
    let err = view(&[entry("fs-a", "c", None)], &roots, &folder).unwrap_err();
    assert!(err.contains("not a link"), "{err}");
    assert!(folder.join("c").is_dir());
    // a missing checkout is named and no link is made
    let done = view(&[entry("fs-gone", "gone", None)], &roots, &folder).unwrap();
    assert_eq!(done.missing, ["fs-gone"]);
}

#[cfg(unix)]
#[test]
fn the_view_folder_is_refused_in_a_git_work_tree_and_when_it_is_not_empty_and_not_its_own() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    put(&root.join("fs-a/Cargo.toml"), "");
    let roots = [root];
    let entries = [entry("fs-a", "a", None)];
    let repo = t.path().join("repo");
    fs::create_dir_all(repo.join(".git")).unwrap();
    let err = view(&entries, &roots, &repo.join("links")).unwrap_err();
    assert!(err.contains("git work tree"), "{err}");
    let foreign = t.path().join("foreign");
    put(&foreign.join("data.txt"), "x");
    let err = view(&entries, &roots, &foreign).unwrap_err();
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
fn the_table_path_decides_only_for_crates_of_named_repos() {
    let t = tempfile::tempdir().unwrap();
    let base = t.path();
    // the same two crates in two clones
    crate_in(&base.join("one/fs-thing"), "fs-thing");
    crate_in(&base.join("two/fs-thing"), "fs-thing");
    crate_in(&base.join("one/fs-other"), "fs-other");
    crate_in(&base.join("two/fs-other"), "fs-other");
    let wanted: BTreeSet<String> = ["fs-thing", "fs-other"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let roots = [base.to_path_buf()];
    let plain = find(&wanted, &roots, 3);
    assert_eq!(
        plain.ambiguous.len(),
        2,
        "without the table both are ambiguous"
    );
    let mut linked = BTreeMap::new();
    linked.insert("fs-thing".to_owned(), base.join("one/fs-thing"));
    let found = find_linked(&wanted, &roots, 3, &linked);
    assert_eq!(
        found.patched.get("fs-thing"),
        Some(&base.join("one/fs-thing"))
    );
    assert_eq!(
        found.ambiguous.len(),
        1,
        "fs-other is named by no entry and stays ambiguous"
    );
    assert_eq!(found.ambiguous[0].0, "fs-other");
    // linked_paths keeps only entries that exist
    let entries = [
        entry("fs-thing", "thing", Some("one/fs-thing")),
        entry("fs-no", "no", None),
    ];
    let map = linked_paths(&entries, &roots);
    assert_eq!(map.len(), 1);
}
