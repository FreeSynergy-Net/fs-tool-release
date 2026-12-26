//! Pattern: Arrange-Act-Assert (the import list: written from an old index, byte-equal on a second run, read back, malformed input refused).

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    import_list_from_index, parse_import_file, render_import_file, ImportRow, Row,
};

fn old_index() -> BTreeMap<String, String> {
    let a = Row::new("fs-lib-a", "0.1.0", "aa").line();
    let a2 = Row::new("fs-lib-a", "0.2.0", "a2").line();
    let b = Row::new("fs-lib-b", "0.1.0", "bb").line();
    BTreeMap::from([
        ("fs/-l/fs-lib-a".to_string(), format!("{a}\n{a2}\n")),
        ("fs/-l/fs-lib-b".to_string(), format!("{b}\n")),
        ("config.json".to_string(), "{\"dl\":\"x\"}".to_string()),
    ])
}

#[test]
fn f1_the_list_comes_from_every_version_line_and_ignores_config_json() {
    let list = import_list_from_index(&old_index()).expect("list");
    let got: Vec<_> = list
        .iter()
        .map(|r| (r.name.as_str(), r.version.as_str(), r.sha256.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("fs-lib-a", "0.1.0", "aa"),
            ("fs-lib-a", "0.2.0", "a2"),
            ("fs-lib-b", "0.1.0", "bb")
        ]
    );
}

#[test]
fn f2_the_file_names_its_commit_and_a_second_run_is_byte_equal() {
    let list = import_list_from_index(&old_index()).expect("list");
    let one =
        render_import_file("eab685cd24414fc1c390af941019cb4df5279b08", &list).expect("render");
    assert!(
        one.starts_with("# source: fs-crates commit eab685cd24414fc1c390af941019cb4df5279b08\n"),
        "{one}"
    );
    let mut shuffled = list.clone();
    shuffled.reverse();
    assert_eq!(
        one,
        render_import_file("eab685cd24414fc1c390af941019cb4df5279b08", &shuffled).expect("render")
    );
}

#[test]
fn f3_the_file_reads_back_to_the_same_list_and_commit() {
    let list = import_list_from_index(&old_index()).expect("list");
    let text =
        render_import_file("eab685cd24414fc1c390af941019cb4df5279b08", &list).expect("render");
    let (commit, back) = parse_import_file(&text).expect("parse");
    assert_eq!(commit, "eab685cd24414fc1c390af941019cb4df5279b08");
    assert_eq!(back, list);
}

#[test]
fn f4_a_file_without_the_commit_line_a_duplicate_or_a_garbage_line_is_refused() {
    assert!(
        parse_import_file("[[import]]\nname = \"a\"\nversion = \"1\"\nsha256 = \"x\"\n").is_err()
    );
    let twice = "# source: fs-crates commit eab685cd24414fc1c390af941019cb4df5279b08\n\n[[import]]\nname = \"a\"\nversion = \"1\"\nsha256 = \"x\"\n\n[[import]]\nname = \"a\"\nversion = \"1\"\nsha256 = \"y\"\n";
    assert!(parse_import_file(twice).is_err());
    let mut index = old_index();
    index.insert("fs/-l/fs-lib-c".into(), "garbage\n".into());
    assert!(import_list_from_index(&index).is_err());
    let _ = ImportRow {
        name: String::new(),
        version: String::new(),
        sha256: String::new(),
    };
}

#[test]
fn y1_the_yank_state_of_the_old_index_becomes_yank_lines() {
    let mut yanked = Row::new("fs-lib-a", "0.1.0", "aa");
    yanked.yanked = true;
    let index = BTreeMap::from([(
        "fs/-l/fs-lib-a".to_string(),
        format!(
            "{}\n{}\n",
            yanked.line(),
            Row::new("fs-lib-a", "0.2.0", "a2").line()
        ),
    )]);
    let yanks = fs_tool_index_generator::yanks_from_index(
        &index,
        "eab685cd24414fc1c390af941019cb4df5279b08",
    )
    .expect("yanks");
    assert_eq!(yanks.len(), 1);
    assert_eq!(
        (yanks[0].name.as_str(), yanks[0].version.as_str()),
        ("fs-lib-a", "0.1.0")
    );
    assert!(yanks[0]
        .reason
        .contains("eab685cd24414fc1c390af941019cb4df5279b08"));
}

#[test]
fn n8_the_commit_on_the_first_line_must_be_forty_lowercase_hex_digits() {
    for bad in [
        "eab685cd",
        "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
        "",
        // one spelling only: an upper case commit is the same commit and must not pass a string compare
        "EAB685CD24414FC1C390AF941019CB4DF5279B08",
    ] {
        let text = format!("# source: fs-crates commit {bad}\n");
        assert!(parse_import_file(&text).is_err(), "{bad}");
    }
}

#[test]
fn n13_a_yank_file_is_checked_like_the_import_file() {
    use fs_tool_index_generator::{parse_yanks_file, render_yanks_file};
    let commit = "eab685cd24414fc1c390af941019cb4df5279b08";
    let yanks = vec![fs_tool_index_generator::ListedVersion {
        name: "fs-lib-a".to_string(),
        version: "0.1.0".to_string(),
        reason: "bad".to_string(),
    }];
    let text = render_yanks_file(commit, &yanks).expect("render");
    assert_eq!(
        parse_yanks_file(&text).expect("parse"),
        (commit.to_string(), yanks)
    );
    assert!(parse_yanks_file("[[yank]]\nname = \"a\"\nversion = \"1\"\nreason = \"r\"\n").is_err());
    let twice =
        format!("{text}\n[[yank]]\nname = \"fs-lib-a\"\nversion = \"0.1.0\"\nreason = \"again\"\n");
    assert!(parse_yanks_file(&twice).is_err());
}
