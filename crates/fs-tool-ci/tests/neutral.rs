//! `fs-release check-neutral`: exit codes by mode.

use std::fs;

fn run(args: &[&str]) -> i32 {
    let mut v = vec!["fs-release".to_string(), "check-neutral".to_string()];
    v.extend(args.iter().map(ToString::to_string));
    fs_tool_ci::cli::main_with(v)
}

#[test]
fn modes_and_exit_codes() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir_all(d.path().join("forms")).unwrap();
    fs::write(d.path().join("forms/f.toml"), "a = \"egui\"\n").unwrap();
    let dir = d.path().to_str().unwrap();
    assert_eq!(run(&[dir]), 1);
    assert_eq!(run(&[dir, "--mode", "block"]), 1);
    assert_eq!(run(&[dir, "--mode", "warn"]), 0);
    assert_eq!(run(&[dir, "--mode", "off"]), 0);
    assert_eq!(run(&[dir, "--mode", "loud"]), 2);
    fs::write(d.path().join("forms/f.toml"), "a = \"fine\"\n").unwrap();
    assert_eq!(run(&[dir]), 0);
}
