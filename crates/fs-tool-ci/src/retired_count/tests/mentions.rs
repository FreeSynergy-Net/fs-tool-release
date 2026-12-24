//! Pattern: Arrange-Act-Assert (the third count of `retired-count`: an old `fs-*` crate name in any other tracked text file; the pure line test, and the command over real git repos).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;

use super::support::{git, scratch};

use crate::retired_count::{names_in_line, read_mentions, run, Allowed, Mention, RetiredCountArgs};

fn names() -> BTreeSet<String> {
    BTreeSet::from(["fs-types".to_string(), "fs-records".to_string()])
}

#[test]
fn l1_a_name_counts_only_as_a_whole_token_and_the_identifier_spelling_counts_too() {
    let hit = |l: &str| names_in_line(l, &names());
    assert_eq!(
        hit("use `fs-types` here, and (fs-records)."),
        vec!["fs-records", "fs-types"]
    );
    assert_eq!(hit("crates/fs-types/src/lib.rs"), vec!["fs-types"]);
    assert_eq!(hit("use fs_types::Thing;"), vec!["fs-types"]);
    let mixed = BTreeSet::from(["fs-a-b".to_string()]);
    assert_eq!(names_in_line("fs_a-b and fs-a_b", &mixed), vec!["fs-a-b"]);
    assert_eq!(
        hit("fs-types-records and fs-kernel-types and my-fs-types"),
        Vec::<String>::new()
    );
    assert_eq!(hit("fs_types_extra and xfs_types"), Vec::<String>::new());
}

#[test]
fn l2_the_allowed_list_needs_a_reason_and_matches_repo_and_path() {
    assert!(Allowed::parse("*\t**/CHANGELOG.md\n").is_err());
    assert!(Allowed::parse("*\t**/CHANGELOG.md\t \n").is_err());
    let allowed =
        Allowed::parse("# c\n*\t**/CHANGELOG.md\thistory\nfs-a\tdata/map.tsv\trename data\n")
            .expect("parse");
    assert!(allowed.allows("fs-b", "crates/x/CHANGELOG.md"));
    assert!(allowed.allows("fs-a", "data/map.tsv"));
    assert!(!allowed.allows("fs-b", "data/map.tsv"));
    assert!(!allowed.allows("fs-a", "data/map.tsv.bak"));
}

// ---- the command over real git repos and a fake `gh`

/// A repo `fs-a` with `files` on main (bytes), its origin under `<base>/origins/FreeSynergy-Net/fs-a`, and the rc of the command over it.
fn rc_with(name: &str, files: &[(&str, &[u8])]) -> i32 {
    rc_only(name, files, &[])
}

/// The same, counting only the old names in `only` (all when empty).
fn rc_only(name: &str, files: &[(&str, &[u8])], only: &[&str]) -> i32 {
    rc_full(name, files, only, None)
}

/// One command run at a time: the fake `gh` is written and then executed, and a process forked by another test thread while the write
/// handle is open would make the exec fail with ETXTBSY (card K1 of Advisor4).
static ONE_RUN: Mutex<()> = Mutex::new(());

/// The same, writing the doc list to `doc_list` when given.
fn rc_full(name: &str, files: &[(&str, &[u8])], only: &[&str], doc_list: Option<PathBuf>) -> i32 {
    let _one = ONE_RUN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let base = scratch(name);
    let origin = base.join("origins/FreeSynergy-Net/fs-a");
    std::fs::create_dir_all(&origin).expect("mkdir");
    git(&origin, &["init", "-q", "-b", "main"]);
    for (path, bytes) in files {
        let full = origin.join(path);
        std::fs::create_dir_all(full.parent().expect("parent")).expect("mkdir");
        std::fs::write(full, bytes).expect("write");
    }
    git(&origin, &["add", "-A"]);
    git(&origin, &["commit", "-q", "-m", "init", "--allow-empty"]);
    let clone = base.join("clones/fs-a");
    std::fs::create_dir_all(clone.parent().expect("parent")).expect("mkdir");
    git(
        &base,
        &[
            "clone",
            "-q",
            origin.to_str().expect("utf8"),
            clone.to_str().expect("utf8"),
        ],
    );
    let list = base.join("repos.tsv");
    std::fs::write(&list, format!("FreeSynergy-Net/fs-a\t{}", clone.display())).expect("list");
    std::fs::write(
        base.join("org.json"),
        r#"[[{"full_name":"FreeSynergy-Net/fs-a","archived":false}]]"#,
    )
    .expect("org");
    let gh = base.join("gh");
    std::fs::write(&gh, "#!/bin/sh\ncat \"$(dirname \"$0\")/org.json\"\n").expect("gh");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let mut args = RetiredCountArgs::for_test(list, gh, base.join("origins")).only(only);
    if let Some(path) = doc_list {
        args = args.doc_list(path);
    }
    run(&args)
}

#[test]
fn m1_a_workflow_that_names_an_old_crate_is_red_a_doc_is_not() {
    assert_eq!(
        rc_with("m1a", &[("README.md", b"We use fs-types here.\n")]),
        0,
        "a doc mention does not block the deletion gate (it is counted for wave-closed and the doc list)"
    );
    assert_eq!(
        rc_with(
            "m1b",
            &[(".github/workflows/x.yml", b"run: cargo build -p fs-types\n")]
        ),
        1
    );
}

#[test]
fn m2_a_whole_word_miss_and_an_english_word_of_the_list_are_clean() {
    assert_eq!(
        rc_with(
            "m2a",
            &[("README.md", b"fs-types-records and fs-kernel-types\n")]
        ),
        0
    );
    // `regenerate` is an old name of the list without the fs- prefix: prose, never looked for
    assert_eq!(
        rc_with("m2b", &[("README.md", b"we regenerate the files\n")]),
        0
    );
}

#[test]
fn m3_an_allowed_history_file_and_a_binary_file_are_clean_the_identifier_spelling_is_red() {
    assert_eq!(
        rc_with(
            "m3a",
            &[
                ("CHANGELOG.md", b"0.1.0: crate fs-types\n"),
                ("sub/CHANGELOG.md", b"fs-records\n")
            ]
        ),
        0
    );
    assert_eq!(rc_with("m3b", &[("blob.bin", b"\0\0fs-types\0")]), 0);
    assert_eq!(rc_with("m3c", &[("src/lib.rs", b"use fs_types::X;\n")]), 1);
    // a MIXED spelling of a several-dash old name (`fs-object-model`) is a candidate for git grep too
    assert_eq!(
        rc_with(
            "m3d",
            &[(
                "src/lib.rs",
                b"use fs_object-model::X;
"
            )]
        ),
        1
    );
}

#[test]
fn m4_name_counts_one_old_name_only_and_an_unknown_name_is_rc_2() {
    let files: &[(&str, &[u8])] = &[("scripts/build.sh", b"cargo build -p fs-types\n")];
    assert_eq!(rc_only("m4a", files, &["fs-records"]), 0);
    assert_eq!(rc_only("m4b", files, &["fs-types"]), 1);
    assert_eq!(rc_only("m4c", files, &["fs-not-in-the-list"]), 2);
}

#[test]
fn m5_a_failing_git_grep_is_an_error_never_a_clean_answer() {
    let dir = scratch("m5");
    git(&dir, &["init", "-q", "-b", "main"]);
    let missing = "0123456789012345678901234567890123456789";
    let result = read_mentions(&dir, "fs-a", missing, &names(), &Allowed::default());
    assert!(result.is_err(), "{result:?}");
}

#[test]
fn m6_a_path_with_a_colon_and_a_non_ascii_name_is_read_whole_and_an_exact_allowed_line_matches_it()
{
    let dir = scratch("m6");
    std::fs::create_dir_all(dir.join("doc")).expect("mkdir");
    std::fs::write(dir.join("doc/ü:x.md"), "fs-types\nplain\nfs-records here\n").expect("write");
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "init"]);
    let sha = String::from_utf8(
        Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["rev-parse", "HEAD"])
            .output()
            .expect("git")
            .stdout,
    )
    .expect("utf8");
    let sha = sha.trim();
    let (found, skipped) =
        read_mentions(&dir, "fs-a", sha, &names(), &Allowed::default()).expect("read");
    assert_eq!(skipped, 0);
    let seen: Vec<_> = found
        .iter()
        .map(|m| (m.file.as_str(), m.line, m.name.as_str()))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("doc/ü:x.md", 1, "fs-types"),
            ("doc/ü:x.md", 3, "fs-records")
        ]
    );
    let allowed =
        Allowed::parse("fs-a\tdoc/ü:x.md\texact path, colon and umlaut\n").expect("parse");
    let (found, skipped) = read_mentions(&dir, "fs-a", sha, &names(), &allowed).expect("read");
    assert_eq!((found.len(), skipped), (0, 2));
}

#[test]
fn m7_docs_are_prose_files_and_everything_else_is_code_or_config() {
    let is_doc = |f: &str| {
        Mention {
            file: f.into(),
            line: 1,
            name: "fs-types".into(),
        }
        .is_doc()
    };
    assert!(is_doc("README.md") && is_doc("docs/A.MD") && is_doc("x/y.rst") && is_doc("a.adoc"));
    assert!(
        !is_doc(".github/workflows/ci.yml")
            && !is_doc("Cargo.toml")
            && !is_doc("src/lib.rs")
            && !is_doc("data/allowed-sources.txt")
            && !is_doc("scripts/build.sh")
            && !is_doc("data/names.tsv")
            && !is_doc("md")
    );
}

#[test]
fn m8_the_doc_list_names_repo_name_and_count_of_doc_mentions_only() {
    let out = scratch("m8-doc-dir").join("m8-doc-list.tsv");
    let _ = std::fs::remove_file(&out);
    let files: &[(&str, &[u8])] = &[
        (
            "README.md",
            b"fs-types here\nand fs-types again, fs-records\n",
        ),
        ("docs/a.rst", b"fs-types\n"),
        ("scripts/x.sh", b"fs-types\n"),
    ];
    // the script is code: the gate is red, and the list holds the docs only
    assert_eq!(rc_full("m8", files, &[], Some(out.clone())), 1);
    let text = std::fs::read_to_string(&out).expect("doc list");
    let rows: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(
        rows,
        vec![
            "FreeSynergy-Net/fs-a\tfs-records\t1",
            "FreeSynergy-Net/fs-a\tfs-types\t3"
        ]
    );
}
