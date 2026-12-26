//! Pattern: Arrange-Act-Assert (the history of the old index as a real git repo: three commits, the line of one crate appears in the second).

mod support_origin;

use std::path::Path;

use fs_tool_index_generator::{path_of, OldIndexHistory};
use fs_tool_index_github::GitOldIndex;
use support_origin::*;

const SUM: &str = "d6eef3af0487d6eef3af0487d6eef3af0487d6eef3af0487d6eef3af0487abcd";

fn line(name: &str, vers: &str, cksum: &str) -> String {
    format!("{{\"name\":\"{name}\",\"vers\":\"{vers}\",\"deps\":[],\"features\":{{}},\"cksum\":\"{cksum}\",\"yanked\":false,\"links\":null}}\n")
}

fn head(dir: &Path) -> String {
    let out = std::process::Command::new(GIT)
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Three commits: first (nothing of ours), second (the crate line), third (a second version). Returns the dir and the three shas.
fn old_index(name: &str) -> (std::path::PathBuf, [String; 3]) {
    let dir = scratch(name);
    git(&dir, &["init", "-q"]);
    let file = dir.join(path_of("fs-kernel-scene-stage"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(dir.join("config.json"), "{}\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    let one = head(&dir);
    std::fs::write(&file, line("fs-kernel-scene-stage", "0.11.0", SUM)).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "two"]);
    let two = head(&dir);
    std::fs::write(
        &file,
        format!(
            "{}{}",
            line("fs-kernel-scene-stage", "0.11.0", SUM),
            line("fs-kernel-scene-stage", "0.12.0", SUM)
        ),
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "three"]);
    let three = head(&dir);
    (dir, [one, two, three])
}

fn history(dir: &Path) -> GitOldIndex {
    GitOldIndex::new(Path::new(GIT), dir)
}

#[test]
fn h1_the_checksum_is_the_one_of_that_commit_and_a_later_version_is_not_there_earlier() {
    let (dir, [one, two, three]) = old_index("old-index-h1");
    let h = history(&dir);
    assert_eq!(
        h.cksum_at(&two, "fs-kernel-scene-stage", "0.11.0")
            .unwrap()
            .as_deref(),
        Some(SUM)
    );
    assert_eq!(
        h.cksum_at(&two, "fs-kernel-scene-stage", "0.12.0").unwrap(),
        None,
        "0.12.0 came with the third commit"
    );
    assert_eq!(
        h.cksum_at(&three, "fs-kernel-scene-stage", "0.12.0")
            .unwrap()
            .as_deref(),
        Some(SUM)
    );
    assert_eq!(
        h.cksum_at(&one, "fs-kernel-scene-stage", "0.11.0").unwrap(),
        None,
        "the file is not there at all"
    );
}

#[test]
fn h2_ancestry_answers_yes_and_no_and_a_commit_is_its_own_ancestor() {
    let (dir, [one, two, three]) = old_index("old-index-h2");
    let h = history(&dir);
    assert!(h.is_ancestor(&one, &three).unwrap());
    assert!(h.is_ancestor(&two, &two).unwrap());
    assert!(!h.is_ancestor(&three, &one).unwrap());
}

#[test]
fn h3_anything_that_is_not_a_plain_commit_is_an_error_before_git_sees_it() {
    let (dir, [_, two, _]) = old_index("old-index-h3");
    let h = history(&dir);
    for bad in [
        "--output=x",
        "main",
        "HEAD",
        &two.to_uppercase(),
        &two[..10],
        "",
        &format!("{two}^"),
    ] {
        assert!(
            h.cksum_at(bad, "fs-kernel-scene-stage", "0.11.0").is_err(),
            "{bad:?}"
        );
        assert!(h.is_ancestor(bad, &two).is_err(), "{bad:?}");
        assert!(h.is_ancestor(&two, bad).is_err(), "{bad:?}");
    }
}

#[test]
fn h4_a_commit_the_checkout_does_not_have_is_an_error_not_a_no() {
    let (dir, _) = old_index("old-index-h4");
    let h = history(&dir);
    let unknown = "9".repeat(40);
    assert!(h
        .cksum_at(&unknown, "fs-kernel-scene-stage", "0.11.0")
        .is_err());
    assert!(h.is_ancestor(&unknown, &unknown).is_err());
}

#[test]
fn h5_a_folder_that_is_no_repo_is_an_error() {
    let dir = scratch("old-index-h5");
    let h = history(&dir);
    assert!(h.is_ancestor(&"a".repeat(40), &"b".repeat(40)).is_err());
}

#[test]
fn h6_a_version_that_stands_twice_in_the_file_of_a_commit_is_an_error_not_the_first() {
    let dir = scratch("old-index-h6");
    git(&dir, &["init", "-q"]);
    let file = dir.join(path_of("fs-kernel-scene-stage"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let other = "e".repeat(64);
    std::fs::write(
        &file,
        format!(
            "{}{}",
            line("fs-kernel-scene-stage", "0.11.0", SUM),
            line("fs-kernel-scene-stage", "0.11.0", &other)
        ),
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "twice"]);
    let at = head(&dir);
    assert!(history(&dir)
        .cksum_at(&at, "fs-kernel-scene-stage", "0.11.0")
        .is_err());
}

#[test]
fn h7_a_file_of_a_commit_comes_back_whole_a_missing_one_is_none_and_a_too_long_one_is_an_error() {
    let (dir, [one, two, _]) = old_index("old-index-h7");
    let h = history(&dir);
    let path = path_of("fs-kernel-scene-stage");
    let whole = h
        .blob_at(&two, &path, 1_000_000)
        .unwrap()
        .expect("the file is in the second commit");
    assert_eq!(
        String::from_utf8(whole.clone()).unwrap(),
        line("fs-kernel-scene-stage", "0.11.0", SUM)
    );
    assert_eq!(
        h.blob_at(&one, &path, 1_000_000).unwrap(),
        None,
        "not in the first commit"
    );
    let cap = whole.len() as u64;
    assert!(
        h.blob_at(&two, &path, cap).unwrap().is_some(),
        "exactly at the cap is fine"
    );
    assert!(
        h.blob_at(&two, &path, cap - 1).is_err(),
        "one byte over the cap is refused"
    );
    assert!(
        h.blob_at("main", &path, 1_000_000).is_err(),
        "only a plain commit"
    );
}
