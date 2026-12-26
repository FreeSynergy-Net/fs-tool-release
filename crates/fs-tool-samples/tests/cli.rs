//! Pattern: none (test). The workflow word `samples.make` on a module folder: write, `--check` green, `--check` red after an edit, a
//! refused wish, wrong words. Folders live under the target folder of cargo, never in the system temp folder.

mod support;

use std::path::{Path, PathBuf};

use fs_tool_samples::cli::{run, WORD};
use support::fixture;

fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("samples-cli")
        .join(name);
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(dir.join("catalog")).expect("folder");
    std::fs::copy(
        fixture("sound/catalog/commands.json"),
        dir.join("catalog/commands.json"),
    )
    .expect("sheet");
    dir
}

fn call(words: &[&str]) -> (Result<i32, String>, String) {
    let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    let mut out = Vec::new();
    let code = run(&words, &mut out);
    (code, String::from_utf8(out).expect("utf-8"))
}

#[test]
fn the_word_writes_and_checks_the_file() {
    let dir = folder("write");
    let path = dir.to_str().expect("path");
    let (code, out) = call(&[WORD, path]);
    assert_eq!(code, Ok(0), "{out}");
    let written = std::fs::read_to_string(dir.join("samples.toml")).expect("written");
    assert!(
        written.ends_with("source = \"sound.sample\"\n"),
        "{written}"
    );
    assert_eq!(call(&[WORD, path, "--check"]).0, Ok(0));
    std::fs::write(
        dir.join("samples.toml"),
        written.replace("sound.sample", "noise.sample"),
    )
    .expect("edit");
    let (code, out) = call(&[WORD, path, "--check"]);
    assert_eq!(code, Ok(1));
    assert!(out.contains("line 2"), "{out}");
}

#[test]
fn check_without_a_file_is_red() {
    let dir = folder("missing");
    let (code, out) = call(&[WORD, dir.to_str().expect("path"), "--check"]);
    assert_eq!(code, Ok(1));
    assert!(out.contains("is missing"), "{out}");
}

#[test]
fn a_wish_is_refused_by_name_while_no_generator_is_wired() {
    let dir = folder("wish");
    let description = fixture("sound/description.toml");
    let (code, out) = call(&[
        WORD,
        dir.to_str().expect("path"),
        "--description",
        description.to_str().expect("path"),
    ]);
    assert_eq!(code, Ok(1));
    assert!(out.contains("samples.no-generator: sounds"), "{out}");
    assert!(!dir.join("samples.toml").exists(), "nothing is written");
}

#[test]
fn wrong_words_are_refused() {
    assert!(call(&["sample.make", "."]).0.is_err());
    assert!(call(&[]).0.is_err());
    assert!(call(&[WORD]).0.is_err());
    assert!(call(&[WORD, ".", "--colour"]).0.is_err());
    assert!(call(&[WORD, ".", "--description"]).0.is_err());
}
