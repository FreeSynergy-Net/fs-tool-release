//! Pattern: none (test). Gate `program-code` (decision 8e of 01.12.): no `end`, `replaced_by` is a list, `file-unknown` is red only for code, the kinds of data live in one file.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod pcode;

use fs_release::program_code::{check, Level};
use pcode::*;

#[test]
fn a_listed_program_has_no_date_at_all_it_is_held_to_its_numbers_whenever_it_runs() {
    assert_eq!(listed(&old(1, 1)).0, Vec::<String>::new());
    assert_eq!(listed(&old(4, 1)).0.len(), 1);
}

fn exec_tree(files: &[(&str, &str)], exec: &[&str]) -> tempfile::TempDir {
    let d = tree(files);
    #[cfg(unix)]
    for e in exec {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(d.path().join(e), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(not(unix))]
    let _ = exec;
    d
}

#[test]
fn mutant_py_sh_js_and_other_code_extensions_are_red() {
    for p in [
        "tools/a.py",
        "run.sh",
        "docs/x.js",
        "a.ts",
        "b.c",
        "c.cpp",
        "d.h",
        "e.go",
        "f.wasm",
    ] {
        let r = red_of(&with(&[(p, "x\n")]));
        assert!(
            r.iter().any(|m| m.starts_with(&format!("{p}:"))),
            "{p}: {r:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn mutant_an_executable_file_without_an_extension_is_red_even_in_a_known_folder() {
    let d = exec_tree(
        &with(&[("run", "x\n"), ("docs/tool", "x\n")]),
        &["run", "docs/tool"],
    );
    let (r, _) = run(d.path(), ID, "FreeSynergy-Net/fs-clean", &list());
    assert_eq!(r.len(), 2, "{r:?}");
}

#[test]
fn mutant_binary_magic_and_a_cargo_table_under_other_names_are_red() {
    let d = tree(&with(&[
        ("lib.dat", "\u{7f}ELFxxxx"),
        ("forms/x.toml", "[package]\nname = \"x\"\n"),
    ]));
    let (r, _) = run(d.path(), ID, "FreeSynergy-Net/fs-clean", &list());
    assert_eq!(r.len(), 2, "{r:?}");
    let ok = red_of(&with(&[("forms/y.toml", "a = 1\n[table]\nb = 2\n")]));
    assert_eq!(ok, Vec::<String>::new());
}

#[test]
fn an_unknown_extension_is_only_a_hint_with_the_file_list_never_red() {
    let d = tree(&with(&[("data/a.xyz", "x\n"), ("b.unknown", "x\n")]));
    let (f, _, line) = check(d.path(), ID, "FreeSynergy-Net/fs-clean", &list());
    assert!(f.iter().all(|f| f.level != Level::Red), "{f:?}");
    let hint = f.iter().find(|f| f.level == Level::Warn).expect("a hint");
    assert!(
        hint.message.contains("data/a.xyz") && hint.message.contains("b.unknown"),
        "{hint:?}"
    );
    assert_eq!(line, "program-code: FreeSynergy-Net/fs-clean clean");
}

#[test]
fn the_kinds_of_data_live_in_one_extendable_file() {
    use fs_release::program_code::Kinds;
    let k = Kinds::embedded();
    for p in [
        "scaffold.toml",
        "README.md",
        "forms/a.toml",
        "schema/a.capnp",
        "texts/de/a.mf2",
        ".github/workflows/check.yml",
        "icons/a.svg",
        "docs/x.md",
    ] {
        assert!(k.is_known(p), "{p}");
    }
    for p in ["a.xyz", "forms/a.json", "texts/a.txt", "sub/README.md"] {
        assert!(!k.is_known(p), "{p}");
    }
    let more = Kinds::parse(
        "root_files = [\"x.dat\"]\n[[dir]]\npath = \"media/\"\nextensions = [\"ogg\"]\n",
    )
    .unwrap();
    assert!(
        more.is_known("x.dat") && more.is_known("media/a.OGG") && !more.is_known("media/a.mp3")
    );
}

#[test]
fn mutant_a_shebang_file_without_the_execute_bit_or_a_code_extension_is_red_everywhere() {
    for p in [
        "tools/gen",
        "docs/run",
        "sample-data/x",
        "packaging/build",
        "icons/a",
        "gen",
    ] {
        for body in ["#!/usr/bin/env python3\nprint()\n", "#!/bin/sh\necho\n"] {
            let r = red_of(&with(&[(p, body)]));
            assert!(
                r.iter().any(|m| m.starts_with(&format!("{p}:"))),
                "{p}: {r:?}"
            );
        }
    }
    // an inner attribute at the top of a data-kind file is Rust (red by content), not a shebang case
    let r = red_of(&with(&[("sample-data/x.dat", "#![allow(dead_code)]\n")]));
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("Rust"), "{r:?}");
    // a markdown title or a toml comment is no shebang
    assert_eq!(
        red_of(&with(&[
            ("docs/a.md", "# Title\n"),
            ("forms/b.toml", "# c\na = 1\n")
        ])),
        Vec::<String>::new()
    );
}

#[test]
fn a_text_that_starts_with_mz_is_not_a_binary() {
    assert_eq!(
        red_of(&with(&[("docs/names.md", "MZ is a name\n")])),
        Vec::<String>::new()
    );
}

const LAYOUT_NEW: &str = "[layout]\nformat = 2\nname = \"fs-x-layout\"\nprogram = \"x\"\nversion = \"0.0.1\"\nhost = \"fs-forms-run\"\n\n[[file]]\nrole = \"exchange\"\n";
const LAYOUT_OLD: &str = "[package]\nname = \"fs-x-layout\"\nprogram = \"x\"\nversion = \"0.0.1\"\nhost = \"fs-forms-run\"\n\n[[file]]\nrole = \"exchange\"\n";
const LAYOUT_PATH: &str = "packaging/layout/fs-x-layout.toml";

#[test]
fn a_layout_table_file_is_clean_and_a_package_shaped_layout_file_is_red() {
    let ok = red_of(&with(&[(LAYOUT_PATH, LAYOUT_NEW)]));
    assert_eq!(ok, Vec::<String>::new());
    let red = red_of(&with(&[(LAYOUT_PATH, LAYOUT_OLD)]));
    assert_eq!(red.len(), 1, "{red:?}");
}
