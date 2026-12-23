//! Pattern: Arrange-Act-Assert (head e2b: the lists are read from `origin/main` of a real git origin built in the target tmp dir; a failed fetch,
//! a file that is not on origin/main, a working-tree edit that is not committed and a path outside `data/` are all errors).

use std::path::{Path, PathBuf};
use std::process::Command;

use fs_tool_index_generator::SecurityNames;
use fs_tool_index_github::{load_tool_data, OriginReader};

const GIT: &str = "/usr/bin/git";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const COMMIT: &str = "eab685cd24414fc1c390af941019cb4df5279b08";

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new(GIT)
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

/// An origin repo with the five data files committed on main, and a clone of it that is the tool checkout.
fn origin_and_clone(name: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let root = scratch(name);
    let (origin, clone) = (root.join("origin"), root.join("clone"));
    std::fs::create_dir_all(origin.join("data")).expect("mkdir");
    git(&origin, &["init", "-q"]);
    for (file, text) in files {
        std::fs::write(origin.join("data").join(file), text).expect("write");
    }
    git(&origin, &["add", "-A"]);
    git(&origin, &["commit", "-q", "-m", "data"]);
    let out = Command::new(GIT)
        .args(["clone", "-q"])
        .arg(&origin)
        .arg(&clone)
        .output()
        .expect("clone");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    (origin, clone)
}

fn all_files() -> Vec<(&'static str, String)> {
    vec![
        ("accepted-release-workflows.toml", format!("changed_by = \"rows\"\n[[workflow]]\ntag = \"v0.3.0\"\nsha = \"{SHA}\"\n")),
        ("crate-owners-pinned.toml", "changed_by = \"rows\"\n[[pin]]\nname = \"fs-signing-x\"\nrepo = \"FreeSynergy-Net/fs-signing\"\n".into()),
        ("crate-owner-transfers.toml", "changed_by = \"rows\"\n".into()),
        ("crate-skip.toml", "changed_by = \"rows\"\n".into()),
        ("allowed-registries.toml", "changed_by = \"rows\"\n[[registry]]\nurl = \"https://example.invalid/index\"\n".into()),
        ("crate-yanks.toml", format!("# source: fs-crates commit {COMMIT}\n\n[[yank]]\nname = \"fs-lib-a\"\nreason = \"bad\"\nversion = \"0.1.0\"\n")),
        ("crate-import.toml", format!("# source: fs-crates commit {COMMIT}\n\n[[import]]\nname = \"fs-lib-a\"\nsha256 = \"aa\"\nversion = \"0.1.0\"\n")),
        ("security-list.toml", "[[approval.prefix]]\nname = \"fs-signing-\"\nreason = \"signing\"\n[[approval.repo]]\nname = \"fs-lib-vault\"\nreason = \"vault\"\n".into()),
    ]
}

/// The tool checkout trusts the test origin (a folder) only through the test-double feature.
fn reader(origin: &Path, clone: &Path) -> OriginReader {
    OriginReader::production(&[GIT], clone)
        .expect("git")
        .allowing_origin(origin.to_str().expect("utf-8 path"))
}

fn refs<'a>(files: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
    files.iter().map(|(n, t)| (*n, t.as_str())).collect()
}

#[test]
fn t1_every_list_is_read_from_origin_main_and_the_security_list_answers_for_names() {
    let files = all_files();
    let (origin, clone) = origin_and_clone("tool-data-t1", &refs(&files));
    let data = load_tool_data(&reader(&origin, &clone)).expect("data");
    assert_eq!(data.workflows[0].tag, "v0.3.0");
    assert_eq!(data.lists.pinned[0].name, "fs-signing-x");
    assert_eq!(
        data.lists.allowed_registries,
        vec!["https://example.invalid/index".to_string()]
    );
    assert!(data
        .security
        .lists("fs-signing-anything", "FreeSynergy-Net/other"));
    assert!(!data.security.lists("fs-lib-plain", "FreeSynergy-Net/other"));
    // a listed REPO lists every crate it releases, whatever the name (M1)
    assert!(data
        .security
        .lists("fs-lib-plain", "FreeSynergy-Net/fs-lib-vault"));
    // the yank and import lists are read too (M2): nothing is un-yanked or dropped
    assert_eq!(data.lists.yanks[0].name, "fs-lib-a");
    assert_eq!(data.lists.imports[0].version, "0.1.0");
}

#[test]
fn t2_a_working_tree_edit_is_never_read_only_origin_main() {
    let files = all_files();
    let (origin, clone) = origin_and_clone("tool-data-t2", &refs(&files));
    std::fs::write(
        clone.join("data/crate-owners-pinned.toml"),
        "changed_by = \"x\"\n[[pin]]\nname = \"evil\"\nrepo = \"o/r\"\n",
    )
    .expect("edit");
    let data = load_tool_data(&reader(&origin, &clone)).expect("data");
    assert_eq!(data.lists.pinned[0].name, "fs-signing-x");
}

#[test]
fn t3_a_failed_fetch_is_an_error_not_a_stale_list() {
    let files = all_files();
    let (origin, clone) = origin_and_clone("tool-data-t3", &refs(&files));
    std::fs::remove_dir_all(&origin).expect("origin gone");
    let err = load_tool_data(&reader(&origin, &clone)).expect_err("no fetch");
    assert!(err.contains("fetch"), "{err}");
}

#[test]
fn t4_a_list_that_is_not_on_origin_or_not_valid_is_an_error() {
    let mut files = all_files();
    files.retain(|(n, _)| *n != "crate-skip.toml");
    let (origin, clone) = origin_and_clone("tool-data-t4", &refs(&files));
    assert!(load_tool_data(&reader(&origin, &clone)).is_err());
    let mut bad = all_files();
    bad[0].1 = "[[workflow]]\ntag = \"v1\"\nsha = \"abc\"\n".into();
    let (origin, clone) = origin_and_clone("tool-data-t4b", &refs(&bad));
    assert!(load_tool_data(&reader(&origin, &clone)).is_err());
}

#[test]
fn t5_a_missing_security_list_lists_every_name_fail_closed() {
    let mut files = all_files();
    files.retain(|(n, _)| *n != "security-list.toml");
    let (origin, clone) = origin_and_clone("tool-data-t5", &refs(&files));
    let data = load_tool_data(&reader(&origin, &clone)).expect("data");
    assert!(data.security.lists("fs-lib-plain", "FreeSynergy-Net/other"));
}

#[test]
fn t6_only_a_plain_data_path_is_read_and_production_needs_a_listed_git() {
    let files = all_files();
    let (origin, clone) = origin_and_clone("tool-data-t6", &refs(&files));
    let reader = reader(&origin, &clone);
    for bad in [
        "../x",
        "data/../Cargo.toml",
        "Cargo.toml",
        "data/sub/x",
        "data/.hidden",
        "data/",
        "data/a b",
    ] {
        assert!(reader.read(bad).is_err(), "{bad}");
    }
    assert!(OriginReader::production(&["git", "/definitely/not/git"], &clone).is_err());
}

#[test]
fn t7_yank_and_import_lists_that_name_different_commits_are_an_error() {
    let mut files = all_files();
    for (name, text) in &mut files {
        if *name == "crate-yanks.toml" {
            *text = text.replace(COMMIT, "0000000000000000000000000000000000000000");
        }
    }
    let (origin, clone) = origin_and_clone("tool-data-t7", &refs(&files));
    let err = load_tool_data(&reader(&origin, &clone)).expect_err("two commits");
    assert!(err.contains("crate-yanks.toml names"), "{err}");
}

#[test]
fn n21_a_checkout_whose_origin_is_not_the_tool_repo_is_refused_before_the_fetch() {
    let files = all_files();
    let (origin, clone) = origin_and_clone("tool-data-n21", &refs(&files));
    // the production reader knows only the URL of the tool repo: a folder origin is another repo
    let err = load_tool_data(&OriginReader::production(&[GIT], &clone).expect("git"))
        .expect_err("not the tool origin");
    assert!(err.contains("not the tool repo"), "{err}");
    // the same checkout is fine when the test names its origin
    assert!(load_tool_data(&reader(&origin, &clone)).is_ok());
}
