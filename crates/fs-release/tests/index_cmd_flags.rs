//! Pattern: Arrange-Act-Assert (the flags of a pruned run fail closed: `--locks` needs `--served` and `--dropped-in`, so a workflow that forgets one never prunes without the guard).

use std::path::PathBuf;

use fs_release::cli::main_with;

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn generate(dir: &std::path::Path, extra: &[&str]) -> i32 {
    let d = dir.to_str().unwrap();
    let out = dir.join("out");
    let mut all: Vec<String> = [
        "fs-release",
        "index",
        "generate",
        "--tool-checkout",
        d,
        "--old-index",
        d,
        "--scratch",
        d,
        "--out",
        out.to_str().unwrap(),
    ]
    .iter()
    .map(|a| (*a).to_string())
    .collect();
    all.extend(extra.iter().map(|a| (*a).to_string()));
    main_with(all)
}

#[test]
fn f1_locks_without_served_is_refused_by_the_command_line() {
    let dir = folder("index-flags-1");
    let d = dir.to_str().unwrap();
    assert_eq!(generate(&dir, &["--locks", d, "--dropped-in", d]), 2);
}

#[test]
fn f2_locks_without_dropped_in_is_refused_by_the_command_line() {
    let dir = folder("index-flags-2");
    let d = dir.to_str().unwrap();
    assert_eq!(generate(&dir, &["--locks", d, "--served", d]), 2);
}

#[test]
fn f3_served_or_dropped_in_without_locks_is_refused_by_the_command_line() {
    let dir = folder("index-flags-3");
    let d = dir.to_str().unwrap();
    assert_eq!(generate(&dir, &["--served", d]), 2);
    assert_eq!(generate(&dir, &["--dropped-in", d]), 2);
}
