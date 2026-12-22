//! Pattern: Arrange-Act-Assert (the command: `import-file` writes the data, a second run is byte-equal, `verify` is the equality proof and fails
//! when one crate file changed). The old index is built in the target tmp dir of cargo (never `/tmp`).

#![allow(dead_code)]

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use fs_tool_index_generator::{generate_imports, Lists};
use support::{crate_bytes, world};

/// Builds a mini old index as a git repo and returns its HEAD commit.
fn old_index(dir: &Path) -> String {
    let (files, rows) = world(&[
        ("fs-lib-a", "0.1.0", "serde = \"1\""),
        ("fs-lib-b", "0.2.0", ""),
    ]);
    for (path, text) in generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        std::fs::write(file, text).expect("write index file");
    }
    for r in &rows {
        let folder = dir.join("crates").join(&r.name);
        std::fs::create_dir_all(&folder).expect("mkdir");
        std::fs::write(
            folder.join(format!("{}-{}.crate", r.name, r.version)),
            files.0[&(r.name.clone(), r.version.clone())].clone(),
        )
        .expect("write crate");
    }
    std::fs::write(dir.join("config.json"), "{\"dl\":\"x\"}").expect("config");
    git(dir, &["init", "-q"]);
    git(dir, &["add", "-A"]);
    git(
        dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "-m",
            "index",
        ],
    );
    git(dir, &["rev-parse", "HEAD"])
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn tool(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fs-tool-index-generator"))
        .args(args)
        .output()
        .expect("run the command")
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

#[test]
fn x1_import_file_is_byte_equal_on_a_second_run_and_verify_proves_every_row() {
    let root = scratch("command-x1");
    let index = root.join("old");
    let commit = old_index(&index);
    let (out1, out2) = (root.join("out1"), root.join("out2"));
    std::fs::create_dir_all(&out1).expect("mkdir");
    std::fs::create_dir_all(&out2).expect("mkdir");
    let (i, a, b) = (
        index.to_str().expect("utf8"),
        out1.to_str().expect("utf8"),
        out2.to_str().expect("utf8"),
    );
    assert!(tool(&["import-file", i, &commit, a]).status.success());
    assert!(tool(&["import-file", i, &commit, b]).status.success());
    for file in ["crate-import.toml", "crate-yanks.toml"] {
        assert_eq!(
            std::fs::read(out1.join(file)).expect("read"),
            std::fs::read(out2.join(file)).expect("read"),
            "{file}"
        );
    }
    let first = std::fs::read_to_string(out1.join("crate-import.toml")).expect("read");
    assert!(first.starts_with(&format!("# source: fs-crates commit {commit}\n")));
    let verify = tool(&[
        "verify",
        i,
        out1.join("crate-import.toml").to_str().expect("utf8"),
        out1.join("crate-yanks.toml").to_str().expect("utf8"),
    ]);
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stderr)
    );
    assert!(String::from_utf8_lossy(&verify.stdout).contains("2 rows generated"));
}

#[test]
fn x2_verify_fails_when_one_crate_file_is_not_the_one_the_index_names() {
    let root = scratch("command-x2");
    let index = root.join("old");
    let commit = old_index(&index);
    let out = root.join("out");
    std::fs::create_dir_all(&out).expect("mkdir");
    let (i, o) = (index.to_str().expect("utf8"), out.to_str().expect("utf8"));
    assert!(tool(&["import-file", i, &commit, o]).status.success());
    // another crate file under the same name: its checksum no longer matches the listed one (the change is committed: the tree stays clean)
    std::fs::write(
        index.join("crates/fs-lib-a/fs-lib-a-0.1.0.crate"),
        crate_bytes("fs-lib-a", "0.1.0", "semver = \"1\""),
    )
    .expect("write");
    let verify = tool(&[
        "verify",
        i,
        out.join("crate-import.toml").to_str().expect("utf8"),
        out.join("crate-yanks.toml").to_str().expect("utf8"),
    ]);
    assert!(!verify.status.success());
    assert!(
        String::from_utf8_lossy(&verify.stderr).contains("uncommitted"),
        "the changed crate file is an uncommitted change"
    );
    git(&index, &["add", "-A"]);
    git(
        &index,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "-m",
            "other crate",
        ],
    );
    let again = tool(&[
        "verify",
        i,
        out.join("crate-import.toml").to_str().expect("utf8"),
        out.join("crate-yanks.toml").to_str().expect("utf8"),
    ]);
    assert!(!again.status.success());
    assert!(
        String::from_utf8_lossy(&again.stderr).contains("the checkout is at"),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
}

#[test]
fn x3_a_commit_that_is_not_forty_hex_digits_is_refused() {
    let root = scratch("command-x3");
    let index = root.join("old");
    old_index(&index);
    assert!(!tool(&[
        "import-file",
        index.to_str().expect("utf8"),
        "eab685cd",
        root.to_str().expect("utf8")
    ])
    .status
    .success());
}
