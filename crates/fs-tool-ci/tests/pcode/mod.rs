//! Test support of the gate `program-code`: the list, trees in temp folders, the command, a repo with `origin/main`.

#![allow(dead_code)] // each test file uses a part of these helpers

use std::fs;
use std::path::Path;

use fs_tool_ci::program_code::{check, Level, List};
use tempfile::TempDir;

pub const ID: u64 = 4242;

pub const LIST: &str = r#"
prefixes = ["lib-", "module-"]
names = ["forms"]
[[library]]
repo = "FreeSynergy-Net/fs-oldlib"
[[legacy]]
repo = "FreeSynergy-Net/fs-old"
repository_id = 777
max_files = 3
max_lines = 10
"#;

pub fn list() -> List {
    List::parse(LIST).unwrap()
}

pub fn tree(files: &[(&str, &str)]) -> TempDir {
    let d = tempfile::tempdir().unwrap();
    for (p, t) in files {
        let f = d.path().join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, t).unwrap();
    }
    d
}

pub const SCAFFOLD: &str = "[program]\nname = \"x\"\n";
pub const CLEAN: &[(&str, &str)] = &[
    ("scaffold.toml", SCAFFOLD),
    ("forms/board.toml", "a = 1\n"),
    ("README.md", "# x\n"),
];

/// (red lines, closing line) for a checkout.
pub fn run(d: &Path, id: u64, repo: &str, list: &List) -> (Vec<String>, String) {
    let (f, _, line) = check(d, id, repo, list);
    let red = f
        .into_iter()
        .filter(|f| f.level == Level::Red)
        .map(|f| format!("{}: {}", f.file, f.message))
        .collect();
    (red, line)
}

pub fn red_of(files: &[(&str, &str)]) -> Vec<String> {
    let d = tree(files);
    run(d.path(), ID, "FreeSynergy-Net/fs-clean", &list()).0
}

pub fn with(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    CLEAN.iter().chain(extra).copied().collect()
}
pub fn old(n: usize, lines_each: usize) -> Vec<(String, String)> {
    (0..n)
        .map(|i| (format!("src/m{i}.rs"), "x\n".repeat(lines_each)))
        .collect()
}

pub fn listed(files: &[(String, String)]) -> (Vec<String>, String) {
    let d = tempfile::tempdir().unwrap();
    for (p, t) in files {
        let f = d.path().join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, t).unwrap();
    }
    run(d.path(), 777, "FreeSynergy-Net/fs-old", &list())
}

pub fn changed(f: impl Fn(&str) -> String) -> List {
    List::parse(&f(LIST)).unwrap()
}

pub fn cli(args: &[&str]) -> (i32, String) {
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_fs-ci"))
        .arg("check-program-code")
        .args(args)
        .output()
        .unwrap();
    (
        o.status.code().unwrap(),
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr),
    )
}

pub fn git(dir: &Path, args: &[&str]) {
    let o = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.org")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.org")
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// A repo whose `origin/main` holds `LIST` at `data/program-code-legacy.toml` (or nothing when `with_list` is false); returns the dir.
pub fn repo_with_origin_main(with_list: bool) -> TempDir {
    let d = tempfile::tempdir().unwrap();
    git(d.path(), &["init", "-q", "-b", "work"]);
    fs::write(d.path().join("README.md"), "x\n").unwrap();
    if with_list {
        fs::create_dir_all(d.path().join("data")).unwrap();
        fs::write(d.path().join("data/program-code-legacy.toml"), LIST).unwrap();
    }
    git(d.path(), &["add", "-A"]);
    git(d.path(), &["commit", "-q", "-m", "x"]);
    git(
        d.path(),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    d
}
