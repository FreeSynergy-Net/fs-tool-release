//! Pattern: Arrange-Act-Assert (the rows of a deployed index as the `previous` map, the reader of an index folder that never follows a link, and
//! two red reasons under one key that are both kept).

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    combine, path_of, read_index_dir, rows_of_index, ImportReport, Report,
};

fn line(name: &str, vers: &str, cksum: &str) -> String {
    format!("{{\"name\":\"{name}\",\"vers\":\"{vers}\",\"deps\":[],\"cksum\":\"{cksum}\",\"features\":{{}},\"yanked\":false}}\n")
}

#[test]
fn p1_the_rows_of_an_index_are_keyed_by_name_and_version() {
    let mut index = BTreeMap::new();
    index.insert(
        path_of("fs-lib-a"),
        format!(
            "{}{}",
            line("fs-lib-a", "0.1.0", "aa"),
            line("fs-lib-a", "0.2.0", "bb")
        ),
    );
    index.insert("config.json".to_string(), "{}".to_string());
    let rows = rows_of_index(&index).expect("rows");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[&("fs-lib-a".into(), "0.2.0".into())].cksum, "bb");
    index.insert("fs/-l/broken".into(), "not a version line\n".into());
    assert!(rows_of_index(&index).is_err(), "a damaged file is an error");
}

#[cfg(unix)]
#[test]
fn p2_a_link_in_an_index_folder_is_never_followed() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("previous-p2");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("fs")).expect("mkdir");
    let outside = dir.join("secret.txt");
    std::fs::write(&outside, "outside").expect("outside");
    std::fs::write(dir.join("fs/real"), line("fs-lib-a", "0.1.0", "aa")).expect("real");
    std::os::unix::fs::symlink(&outside, dir.join("fs/linked")).expect("link");
    std::os::unix::fs::symlink(&dir, dir.join("fs/loop")).expect("loop");
    let files = read_index_dir(&dir).expect("read");
    assert!(files.contains_key("fs/real"));
    assert!(
        !files.contains_key("fs/linked") && !files.keys().any(|k| k.contains("loop")),
        "{:?}",
        files.keys()
    );
}

#[test]
fn p3_two_red_reasons_under_one_key_are_both_kept() {
    let mut attested = Report::default();
    attested
        .red
        .insert("fs-lib-a 0.1.0".into(), "the first reason".into());
    let mut imported = ImportReport::default();
    imported.refused.insert(
        ("fs-lib-a".into(), "0.1.0".into()),
        "the second reason".into(),
    );
    let both = combine(attested, imported);
    let why = both.red.get("fs-lib-a 0.1.0").expect("red");
    assert!(
        why.contains("first reason") && why.contains("second reason"),
        "{why}"
    );
}

#[test]
fn p_a_site_tree_with_crate_files_reads_back_as_exactly_the_index_files() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site-tree-with-crates");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("fs/-l")).expect("mkdir");
    std::fs::create_dir_all(dir.join("crates/fs-lib-a")).expect("mkdir");
    std::fs::write(dir.join("config.json"), "{}\n").expect("config");
    std::fs::write(dir.join("fs/-l/fs-lib-a"), "{\"name\":\"fs-lib-a\"}\n").expect("row");
    // binary bytes that are not UTF-8: reading them as text would fail
    std::fs::write(
        dir.join("crates/fs-lib-a/fs-lib-a-0.1.0.crate"),
        [0x1f, 0x8b, 0xff, 0xfe],
    )
    .expect("crate");
    let read = fs_tool_index_generator::read_index_dir(&dir).expect("a site tree reads");
    let names: Vec<&str> = read.keys().map(String::as_str).collect();
    assert_eq!(names, ["config.json", "fs/-l/fs-lib-a"]);
}
