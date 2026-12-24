//! Pattern: Arrange-Act-Assert (the `MANIFEST.sha256` of a generated site: written sorted, checked whole, and RED on every difference).

use std::collections::BTreeMap;
use std::path::PathBuf;

use fs_tool_index_github::{
    manifest_text, verify_manifest, write_files, write_manifest, MANIFEST_NAME,
};

fn site(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("site-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let mut files = BTreeMap::new();
    files.insert("config.json".to_string(), "{}".to_string());
    files.insert("fs/ab/fs-a".to_string(), "row one\n".to_string());
    files.insert("fs/ab/fs-b".to_string(), "row two\n".to_string());
    let list = manifest_text(&files);
    files.insert(MANIFEST_NAME.to_string(), list);
    write_files(&dir, &files).expect("write the site");
    dir
}

#[test]
fn the_list_is_sorted_and_never_names_itself() {
    let mut files = BTreeMap::new();
    files.insert("b".to_string(), "2".to_string());
    files.insert("a".to_string(), "1".to_string());
    files.insert(MANIFEST_NAME.to_string(), "old".to_string());
    let text = manifest_text(&files);
    let paths: Vec<&str> = text
        .lines()
        .filter_map(|l| l.split_once("  "))
        .map(|(_, p)| p)
        .collect();
    assert_eq!(paths, ["a", "b"]);
    assert!(
        text.starts_with("6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b  a\n")
    );
}

#[test]
fn a_whole_site_verifies() {
    assert_eq!(verify_manifest(&site("whole")), Ok(3));
}

#[test]
fn a_changed_file_is_red() {
    let dir = site("changed");
    std::fs::write(dir.join("fs/ab/fs-a"), "row ONE\n").unwrap();
    assert!(verify_manifest(&dir).unwrap_err().contains("differs"));
}

#[test]
fn a_missing_file_is_red() {
    let dir = site("missing");
    std::fs::remove_file(dir.join("config.json")).unwrap();
    assert!(verify_manifest(&dir).is_err());
}

#[test]
fn an_unlisted_file_is_red() {
    let dir = site("extra");
    std::fs::write(dir.join("fs/ab/fs-c"), "sneaked in\n").unwrap();
    assert!(verify_manifest(&dir)
        .unwrap_err()
        .contains("not in the list"));
}

#[test]
fn a_list_with_a_bad_path_or_order_is_red() {
    let dir = site("bad");
    let good = std::fs::read_to_string(dir.join(MANIFEST_NAME)).unwrap();
    let hash = "0".repeat(64);
    for bad in [
        format!("{hash}  ../outside\n"),
        format!("{hash}  /abs\n"),
        format!("{hash}  {MANIFEST_NAME}\n"),
        format!("{good}{good}"),
        "not a line\n".to_string(),
    ] {
        std::fs::write(dir.join(MANIFEST_NAME), &bad).unwrap();
        assert!(verify_manifest(&dir).is_err(), "{bad}");
    }
}

#[test]
fn a_site_without_a_list_is_red() {
    let dir = site("nolist");
    std::fs::remove_file(dir.join(MANIFEST_NAME)).unwrap();
    assert!(verify_manifest(&dir).is_err());
}

#[test]
fn the_comparison_of_two_index_folders_does_not_read_the_list_as_an_index_file() {
    let dir = site("compare");
    let index = fs_tool_index_generator::read_index_dir(&dir).unwrap();
    assert!(!index.contains_key(MANIFEST_NAME));
    assert!(index.contains_key("fs/ab/fs-a"));
}

#[test]
fn an_empty_list_over_an_empty_site_never_verifies() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site-empty");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(MANIFEST_NAME), "").unwrap();
    assert!(verify_manifest(&dir).unwrap_err().contains("empty"));
    std::fs::remove_file(dir.join(MANIFEST_NAME)).unwrap();
    assert!(write_manifest(&dir).unwrap_err().contains("empty"));
}

#[test]
fn the_one_writer_lists_binary_files_and_its_list_verifies() {
    let dir = site("writer");
    std::fs::create_dir_all(dir.join("crates/fs-a")).unwrap();
    std::fs::write(dir.join("crates/fs-a/fs-a-0.1.0.crate"), [0u8, 159, 255, 1]).unwrap();
    assert_eq!(write_manifest(&dir), Ok(4));
    assert_eq!(verify_manifest(&dir), Ok(4));
    std::fs::write(dir.join("crates/fs-a/fs-a-0.1.0.crate"), [0u8]).unwrap();
    assert!(verify_manifest(&dir).unwrap_err().contains("differs"));
}

#[cfg(unix)]
#[test]
fn a_link_anywhere_in_the_site_is_refused_before_a_listed_file_is_read() {
    let dir = site("link");
    std::os::unix::fs::symlink("/etc/passwd", dir.join("fs/ab/fs-link")).unwrap();
    assert!(verify_manifest(&dir).unwrap_err().contains("link"));
    assert!(write_manifest(&dir).unwrap_err().contains("link"));
}

#[cfg(unix)]
#[test]
fn a_pipe_in_the_site_is_refused_and_never_read() {
    let dir = site("pipe");
    let fifo = dir.join("fs/ab/fs-pipe");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    if made.is_ok_and(|s| s.success()) {
        assert!(verify_manifest(&dir)
            .unwrap_err()
            .contains("not a regular file"));
        assert!(write_manifest(&dir)
            .unwrap_err()
            .contains("not a regular file"));
    }
}
