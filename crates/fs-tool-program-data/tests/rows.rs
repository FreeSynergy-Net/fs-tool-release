//! The rows of the program data mode: the mode key, the five program rows (good, parse error, missing named, unnamed extra, wrong format word) and the legal-path rule.

use std::fs;
use std::path::Path;

use fs_tool_program_data::{cli, legal_path, mode, program, Mode};

const PROGRAM: &str = "format = \"fsp/1\"\nrole = \"program\"\n[program]\nname = \"tasks\"\nversion = \"0.0.24\"\ntitle = \"t\"\nicon = \"i\"\n[[frontend]]\nname = \"board\"\ndescription = \"forms/board.toml\"\nstart = true\n";
const BOARD: &str = "format = \"fsf/1\"\nname = \"board\"\ntitle = \"board-title\"\n";

fn repo(files: &[(&str, &str)]) -> (tempfile::TempDir, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    (
        dir,
        files.iter().map(|(path, _)| (*path).to_owned()).collect(),
    )
}

fn rules(root: &Path, files: &[String]) -> Vec<&'static str> {
    program::check(root, files, &[])
        .iter()
        .map(|finding| finding.rule)
        .collect()
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_good_program_is_green() {
    let (dir, files) = repo(&[("program.toml", PROGRAM), ("forms/board.toml", BOARD)]);
    assert_eq!(rules(dir.path(), &files).len(), 0);
}

#[test]
fn a_program_that_does_not_parse_is_red() {
    let bad = PROGRAM.replace("name = \"tasks\"", "name = \"Tasks Bad\"");
    let (dir, files) = repo(&[("program.toml", &bad), ("forms/board.toml", BOARD)]);
    assert_eq!(rules(dir.path(), &files), ["program-parse"]);
}

#[test]
fn a_named_description_that_is_not_there_is_red() {
    let (dir, files) = repo(&[("program.toml", PROGRAM)]);
    assert_eq!(rules(dir.path(), &files), ["description-missing"]);
}

#[test]
fn a_named_description_that_does_not_parse_or_has_another_name_is_red() {
    let (dir, files) = repo(&[
        ("program.toml", PROGRAM),
        ("forms/board.toml", "format = \"fsf/1\"\nname = \"board\"\n"),
    ]);
    assert_eq!(rules(dir.path(), &files), ["description-parse"]);
    let other = BOARD.replace("name = \"board\"", "name = \"other\"");
    let (dir, files) = repo(&[("program.toml", PROGRAM), ("forms/board.toml", &other)]);
    assert_eq!(rules(dir.path(), &files), ["description-name"]);
}

#[test]
fn a_description_that_program_toml_does_not_name_is_red() {
    let (dir, files) = repo(&[
        ("program.toml", PROGRAM),
        ("forms/board.toml", BOARD),
        ("forms/extra.toml", BOARD),
        ("notes.toml", "format = \"other/1\"\n"),
        ("forms/extra.fsf", BOARD),
    ]);
    assert_eq!(
        rules(dir.path(), &files),
        ["description-unnamed", "description-unnamed"]
    );
}

#[cfg(unix)]
#[test]
fn a_tracked_symbolic_link_is_red_on_every_platform() {
    let (dir, _) = repo(&[("program.toml", PROGRAM), ("forms/board.toml", BOARD)]);
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(args)
                .status()
                .unwrap()
                .success(),
            "{args:?}"
        );
    };
    git(&["init", "-q"]);
    std::os::unix::fs::symlink("forms/board.toml", dir.path().join("link.toml")).unwrap();
    git(&["add", "-A"]);
    assert_eq!(cli::run("legal-paths", dir.path()), 1);
    assert_eq!(cli::run("check", dir.path()), 1);
}

#[test]
fn a_wrong_or_missing_format_word_is_red() {
    for text in [
        PROGRAM.replace("fsp/1", "fs-program/1"),
        PROGRAM.replace("format = \"fsp/1\"\n", ""),
    ] {
        let (dir, files) = repo(&[("program.toml", &text), ("forms/board.toml", BOARD)]);
        assert_eq!(rules(dir.path(), &files), ["format-word"]);
    }
}

#[test]
fn the_mode_key_is_exact() {
    assert_eq!(
        mode::detect(&names(&["program.toml", "README.md"])),
        Mode::ProgramData
    );
    assert_eq!(mode::detect(&names(&["README.md"])), Mode::NotProgram);
    assert_eq!(
        mode::detect(&names(&["program.toml", "Cargo.toml"])),
        Mode::Unknown
    );
    assert_eq!(
        mode::detect(&names(&["program.toml", "scaffold.toml"])),
        Mode::Unknown
    );
    assert_eq!(
        mode::detect(&names(&["program.toml", "commands.toml"])),
        Mode::Unknown
    );
}

#[test]
fn a_path_that_windows_cannot_write_is_red() {
    assert_eq!(
        legal_path::check(&names(&["forms/board.toml", "README.md", "a/b.txt"])).len(),
        0
    );
    for path in [
        "aux.txt",
        "forms/NUL",
        "a/b:c.toml",
        "x/trailing.",
        "x/space ",
        "q?.md",
    ] {
        assert_eq!(legal_path::check(&names(&[path])).len(), 1, "{path}");
    }
    let clash = legal_path::check(&names(&["Readme.md", "README.md"]));
    assert_eq!(clash.len(), 1);
    assert_eq!(clash[0].rule, "path-case-clash");
    let folders = legal_path::check(&names(&["Forms/a.toml", "forms/b.toml", "forms/c.toml"]));
    assert!(
        folders
            .iter()
            .all(|finding| finding.rule == "path-case-clash")
            && !folders.is_empty()
    );
    assert_eq!(legal_path::check(&["d/".repeat(120)]).len(), 1);
}
