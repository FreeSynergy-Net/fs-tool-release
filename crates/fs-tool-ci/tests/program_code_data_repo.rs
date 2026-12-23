//! Pattern: none (test). Family word `data-` (rows of Advisor1 and Advisor4): a data repo is no program but is held STRICTER: no code, nothing unknown; the bare `fs-data` stays a program.

mod pcode;

use pcode::*;

fn data(files: &[(&str, &str)]) -> (Vec<String>, String) {
    let d = tree(files);
    run(d.path(), 4242, "FreeSynergy-Net/fs-data-holidays", &list())
}

#[test]
fn a_data_repo_with_data_licence_and_ci_callers_is_clean() {
    let (red, line) = data(&[
        ("data/holidays.toml", "a = 1\n"),
        ("README.md", "# x\n"),
        (".github/workflows/check.yml", "name: check\n"),
    ]);
    assert_eq!(red, Vec::<String>::new(), "{line}");
    assert!(line.contains("data repo clean"), "{line}");
}

#[test]
fn a_data_repo_is_red_on_code_cargo_and_scripts() {
    for p in ["src/lib.rs", "Cargo.toml", "run.sh", "tools/a.py"] {
        let (red, _) = data(&[("data/x.toml", "a = 1\n"), (p, "x\n")]);
        assert!(
            red.iter().any(|m| m.starts_with(&format!("{p}:"))),
            "{p}: {red:?}"
        );
    }
}

#[test]
fn a_data_repo_is_red_on_a_file_that_is_neither_data_nor_code() {
    let (red, _) = data(&[("data/x.toml", "a = 1\n"), ("notes.weird", "x\n")]);
    assert!(red.iter().any(|m| m.starts_with("notes.weird:")), "{red:?}");
}

#[test]
fn the_bare_program_fs_data_is_not_a_data_repo() {
    let d = tree(&[("scaffold.toml", SCAFFOLD), ("forms/a.toml", "a = 1\n")]);
    let (_, line) = run(d.path(), 99, "FreeSynergy-Net/fs-data", &list());
    assert!(!line.contains("data repo"), "{line}");
}
