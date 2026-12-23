//! Pattern: none (test). Gate `program-code`: every mutant of the specification is red, the clean and the shrunk cases are green; the one rule is shared with `fs-blueprint`.

mod pcode;

use fs_tool_ci::program_code::{check, Level, List, Signal};
use pcode::*;

#[test]
fn a_clean_program_is_green() {
    let d = tree(CLEAN);
    let (f, s, line) = check(d.path(), ID, "FreeSynergy-Net/fs-clean", &list());
    assert!(f.iter().all(|f| f.level != Level::Red), "{f:?}");
    assert!(s.contains(&Signal::Scaffold));
    assert_eq!(line, "program-code: FreeSynergy-Net/fs-clean clean");
}

#[test]
fn mutant_a_new_rs_file_in_a_clean_program_is_red() {
    let r = red_of(&with(&[("src/lib.rs", "// nothing\n")]));
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].starts_with("src/lib.rs:"), "{r:?}");
}

#[test]
fn mutant_a_cargo_toml_with_a_lib_table_is_red() {
    let r = red_of(&with(&[("Cargo.toml", "[lib]\nname = \"x\"\n")]));
    assert!(r.iter().any(|m| m.starts_with("Cargo.toml:")), "{r:?}");
}

#[test]
fn mutant_an_empty_cargo_toml_is_red() {
    let r = red_of(&with(&[("sub/Cargo.toml", "")]));
    assert!(r.iter().any(|m| m.starts_with("sub/Cargo.toml:")), "{r:?}");
}

#[test]
fn mutant_build_rs_is_red() {
    let r = red_of(&with(&[("build.rs", "fn main() {}\n")]));
    assert!(r.iter().any(|m| m.starts_with("build.rs:")), "{r:?}");
}

#[test]
fn mutant_cargo_lock_cargo_dir_and_toolchain_are_red() {
    let r = red_of(&with(&[
        ("Cargo.lock", ""),
        (".cargo/config.toml", ""),
        ("rust-toolchain.toml", ""),
        ("rust-toolchain", ""),
    ]));
    assert_eq!(r.len(), 4, "{r:?}");
}

#[test]
fn mutant_an_rs_file_renamed_to_txt_is_red_by_its_content() {
    let r = red_of(&with(&[(
        "notes.txt",
        "// header\n\nuse std::fs;\nfn main() {}\n",
    )]));
    assert!(r.iter().any(|m| m.starts_with("notes.txt:")), "{r:?}");
    let r = red_of(&with(&[(
        "run",
        "#!/usr/bin/env -S cargo +nightly -Zscript\nfn main() {}\n",
    )]));
    assert_eq!(r.len(), 1, "{r:?}");
    // prose is no Rust
    assert_eq!(
        red_of(&with(&[("notes.txt", "Notes on this file\n")])),
        Vec::<String>::new()
    );
}

#[test]
fn mutant_a_deleted_scaffold_is_still_a_program_by_list_or_by_name() {
    // no scaffold.toml, but listed by id: a program
    let d = tree(&[("src/lib.rs", "x\n")]);
    let (_, s, _) = check(d.path(), 777, "FreeSynergy-Net/lib-thing", &list());
    assert!(!s.is_empty(), "listed id is a signal");
    // no scaffold.toml, not listed, bare name: a program, red
    let (r, _) = run(d.path(), ID, "FreeSynergy-Net/fs-bare", &list());
    assert_eq!(r.len(), 1, "{r:?}");
    // with a prefix, a name of the scheme, or a library name: not a program
    for n in ["fs-lib-x", "fs-forms", "fs-oldlib", "other"] {
        let (r, line) = run(d.path(), ID, &format!("FreeSynergy-Net/{n}"), &list());
        assert!(r.is_empty(), "{n}: {r:?}");
        assert!(line.contains("not a program"), "{line}");
    }
}

#[test]
fn mutant_an_exception_over_rs_does_not_help() {
    let sc = "[program]\nname = \"x\"\n[[exception]]\nwhat = \"a\"\nwhy = \"b\"\nchecked = \"c\"\npaths = [\"src/\"]\ntalk = \"t.md\"\n";
    let r = red_of(&[("scaffold.toml", sc), ("src/extra.rs", "pub fn x() {}\n")]);
    assert_eq!(r.len(), 1, "{r:?}");
}

#[test]
fn a_listed_program_within_its_numbers_is_green_and_says_the_numbers() {
    let (r, line) = listed(&old(3, 3));
    assert!(r.is_empty(), "{r:?}");
    assert_eq!(
        line,
        "program-code: FreeSynergy-Net/fs-old legacy files 3/3 lines 9/10"
    );
}

#[test]
fn mutant_a_listed_program_with_more_files_or_lines_is_red() {
    let (r, _) = listed(&old(4, 1));
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("4 source files"));
    let (r, _) = listed(&old(2, 6));
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("12 lines"));
}

#[test]
fn a_listed_program_that_shrank_is_green() {
    let (r, line) = listed(&old(1, 2));
    assert!(r.is_empty(), "{r:?}");
    assert!(line.contains("files 1/3 lines 2/10"), "{line}");
}

#[test]
fn the_blueprint_hint_and_this_gate_use_the_one_rule() {
    // the same predicate answers for both callers; `fs-blueprint` has no copy (its test `findings.rs` pins the code-in-program finding)
    let src = include_str!("../../fs-blueprint/src/check_exc.rs");
    assert!(src.contains("fs_program_rule::forbidden"));
    assert!(!src.contains("fn is_rust_source"));
    let scan = include_str!("../src/program_code/scan.rs");
    assert!(scan.contains("fs_program_rule::{forbidden"));
}

#[test]
fn the_shipped_list_names_the_known_replacements_as_lists_and_has_no_successor_field() {
    let text = include_str!("../../../data/program-code-legacy.toml");
    assert!(!text.contains("successor"));
    let l = List::parse(text).unwrap();
    let rep = |n: &str| {
        l.legacy
            .iter()
            .find(|e| e.repo.ends_with(n))
            .unwrap()
            .replaced_by
            .clone()
    };
    assert_eq!(
        rep("/fs-packages"),
        ["fs-installer", "fs-module-packages", "fs-module-catalog"]
    );
    // fs-contacts is only planned: the list names existing repos only, so fs-people points at its module
    assert_eq!(rep("/fs-people"), ["fs-module-person"]);
    assert_eq!(
        rep("/fs-texts"),
        [
            "fs-writers",
            "fs-wikis",
            "fs-module-text",
            "fs-module-document"
        ]
    );
    assert_eq!(rep("/fs-draw"), ["fs-module-drawing", "fs-whiteboard"]);
}

#[test]
fn mutant_rs_below_a_target_folder_is_not_hidden() {
    for p in [
        "target/x.rs",
        "crates/a/target/lib.rs",
        "target/debug/Cargo.toml",
    ] {
        let r = red_of(&with(&[(p, "x\n")]));
        assert!(
            r.iter().any(|m| m.starts_with(&format!("{p}:"))),
            "{p}: {r:?}"
        );
    }
}

#[test]
fn mutant_renamed_crate_roots_are_found_by_their_content() {
    for (i, t) in [
        "#![deny(missing_docs)]\n//! doc\nuse a;\n",
        "#[derive(Debug)]\nstruct A;\n",
        "pub(crate) fn f() {}\n",
        "\u{feff}use std::fs;\n",
        "macro_rules! m { () => {} }\n",
        "//! crate doc\n#![forbid(unsafe_code)]\n",
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("renamed{i}.dat");
        let d = tree(&[("scaffold.toml", SCAFFOLD), (name.as_str(), t)]);
        let (r, _) = run(d.path(), ID, "FreeSynergy-Net/fs-clean", &list());
        assert_eq!(r.len(), 1, "{t:?}: {r:?}");
    }
}

#[test]
fn mutant_gitmodules_is_red_not_a_warning() {
    let r = red_of(&with(&[(".gitmodules", "[submodule \"a\"]\n\tpath = a\n")]));
    assert!(r.iter().any(|m| m.starts_with(".gitmodules:")), "{r:?}");
}

const MANIFEST: &str =
    "[package]\nname = \"x\"\nversion = \"0.1.0\"\n\n[dependencies]\na = \"1\"\n";
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"b\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"x\"\nversion = \"0.1.0\"\n";

fn with_cargo(mut files: Vec<(String, String)>) -> Vec<(String, String)> {
    files.push(("Cargo.toml".into(), MANIFEST.into()));
    files.push(("Cargo.lock".into(), LOCK.into()));
    files
}

#[test]
fn a_listed_program_is_held_to_its_source_and_one_more_rs_line_is_red() {
    // at the limit (3 files, 10 lines of source); manifest and lock are not counted
    let mut files = old(2, 3);
    files.push(("src/last.rs".into(), "x\n".repeat(4)));
    let mut files = with_cargo(files);
    let (r, line) = listed(&files);
    assert!(r.is_empty(), "{r:?}");
    assert_eq!(
        line,
        "program-code: FreeSynergy-Net/fs-old legacy files 3/3 lines 10/10"
    );
    // one new line of Rust is red
    files[0].1.push_str("x\n");
    let (r, _) = listed(&files);
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("11 lines"), "{r:?}");
}

#[test]
fn mutant_rust_text_named_like_a_cargo_file_is_counted() {
    for p in ["sub/Cargo.lock", "sub/Cargo.toml"] {
        let mut files = old(1, 1);
        files.push((p.into(), "pub fn x() {}\n".repeat(20)));
        let (r, line) = listed(&files);
        assert!(
            r.iter().any(|m| m.contains("21 lines")),
            "{p}: {r:?} {line}"
        );
    }
}

#[test]
fn mutant_a_toml_file_whose_name_only_ends_in_a_cargo_name_is_counted() {
    // the `#!` line (a TOML comment) makes the `.lock` name code at all; a `.toml` is code by its `[package]` table
    for (p, first) in [
        ("old-Cargo.toml", "[package]\n"),
        ("sub/xCargo.lock", "#!/bin/sh\n[package]\n"),
    ] {
        let mut files = old(1, 1);
        let pad = "# pad\n".repeat(20 - first.lines().count());
        files.push((p.into(), format!("{first}{pad}")));
        let (r, line) = listed(&files);
        assert!(
            r.iter().any(|m| m.contains("21 lines")),
            "{p}: {r:?} {line}"
        );
    }
}

#[test]
fn a_listed_program_with_only_cargo_files_left_keeps_its_entry() {
    let d = tree(&[("Cargo.toml", MANIFEST), ("Cargo.lock", LOCK)]);
    let (f, _, line) = check(d.path(), 777, "FreeSynergy-Net/fs-old", &list());
    assert!(f.iter().all(|f| f.level != Level::Red), "{f:?}");
    assert!(
        !f.iter().any(|f| f.message.contains("can be removed")),
        "{f:?}"
    );
    assert!(line.contains("files 0/3 lines 0/10"), "{line}");
}

#[test]
fn the_uncounted_names_are_exactly_the_two_cargo_files() {
    // a new name here loosens every limit: it needs this test changed and a review
    let data: toml::Table =
        toml::from_str(include_str!("../../../data/program-code-data.toml")).unwrap();
    let names: Vec<&str> = data["uncounted"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(names, ["Cargo.toml", "Cargo.lock"]);
}
