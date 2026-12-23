//! Pattern: none (test). Gate 1, "own crate" from the allow list `allowed-sources.txt` (no name prefix) and the one crates.io exception `capnp-compiler` (decision 8e); every mutant is red.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use fs_release::cli::main_with;
use fs_release::sources::{Gate, Kind, Own};
use support::sources::{git_src, lock, of_own, own, tree, ALLOW, CRATES_IO, REG};

fn n(own: &Own, pkgs: &[(&str, &str, &str)]) -> usize {
    red_with(own, pkgs).len()
}

fn red_with(own: &Own, pkgs: &[(&str, &str, &str)]) -> Vec<String> {
    of_own(
        &[("Cargo.lock", &lock(pkgs))],
        Kind::Program,
        Gate::Lock,
        own,
    )
    .into_iter()
    .map(|f| f.message)
    .collect()
}

#[test]
fn capnp_compiler_from_crates_io_is_green() {
    let g = red_with(&own(), &[("capnp-compiler", "0.2.2", CRATES_IO)]);
    assert!(g.is_empty(), "{g:?}");
    let sparse = "sparse+https://index.crates.io/";
    let g = red_with(&own(), &[("capnp-compiler", "0.2.2", sparse)]);
    assert!(g.is_empty(), "{g:?}");
}

#[test]
fn mutant_another_own_crate_from_crates_io_stays_a_finding() {
    let g = red_with(&own(), &[("fs-objects", "0.1.0", CRATES_IO)]);
    assert!(
        g.iter().any(|m| m.contains("not from the registry")),
        "{g:?}"
    );
}

#[test]
fn mutant_capnp_compiler_from_git_or_from_two_sources_stays_a_finding() {
    let git = git_src("fs-capnpc");
    assert_ne!(n(&own(), &[("capnp-compiler", "0.2.3", &git)]), 0);
    let g = red_with(
        &own(),
        &[
            ("capnp-compiler", "0.2.2", CRATES_IO),
            ("capnp-compiler", "0.2.3", &git),
        ],
    );
    assert!(
        g.iter().any(|m| m.contains("not from the registry")),
        "{g:?}"
    );
}

#[test]
fn a_foreign_crate_with_the_prefix_fs_is_no_finding() {
    // `fs-set-times` comes from crates.io over `cap-std`: seen in the locks of fs-interfaces and fs-capnpc.
    let pkgs = [("fs-set-times", "0.20.3", CRATES_IO)];
    assert_eq!(n(&own(), &pkgs), 0);
    assert_eq!(n(&Own::none(), &pkgs), 0);
}

#[test]
fn own_means_the_allow_list_not_the_name() {
    // Not on the list and not from our git or registry: not ours, whatever the name.
    let pkgs = [("fs-types", "0.0.8", CRATES_IO)];
    assert_eq!(n(&Own::none(), &pkgs), 0);
    // On the list: the same crate from crates.io is a finding.
    assert_ne!(n(&own(), &pkgs), 0);
    // From our registry it is ours even without a list (two versions are red).
    let g = red_with(
        &Own::none(),
        &[("fs-x", "0.1.0", REG), ("fs-x", "0.2.0", REG)],
    );
    assert!(g.iter().any(|m| m.contains("2 versions")), "{g:?}");
}

#[test]
fn a_patch_of_a_listed_crate_is_red_and_of_a_foreign_fs_crate_is_green() {
    let m = |n: &str| {
        format!("[package]\nname = \"a\"\nversion = \"0.1.0\"\n\n[patch.crates-io]\n{n} = {{ version = \"1\" }}\n")
    };
    let f =
        |n: &str, o: &Own| of_own(&[("Cargo.toml", &m(n))], Kind::Program, Gate::Patch, o).len();
    assert_eq!(f("fs-objects", &own()), 1);
    assert_eq!(f("fs-set-times", &own()), 0);
    assert_eq!(f("fs-objects", &Own::none()), 0);
}

#[test]
fn the_allow_list_is_read_with_the_parser_of_the_pull_job() {
    assert!(Own::from_allow_list(ALLOW).is_ok());
    assert!(
        Own::from_allow_list("FreeSynergy-Net/fs-types").is_err(),
        "no first version"
    );
    // a commented line names nobody
    let o = Own::from_allow_list("# FreeSynergy-Net/fs-capnpc 0.2.3 capnp-compiler\n").unwrap();
    assert!(!o.is_name("capnp-compiler"));
}

#[test]
fn the_command_takes_the_list_by_option_and_refuses_a_bad_one() {
    let lock_text = lock(&[
        ("fs-objects", "0.1.0", CRATES_IO),
        ("fs-set-times", "0.20.3", CRATES_IO),
    ]);
    let d = tree(&[
        ("Cargo.lock", &lock_text),
        // gate 4 also looks at the workspace: a clean one
        ("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\npublish = [\"freesynergy\"]\n"),
        ("src/lib.rs", ""),
        ("allow.txt", ALLOW),
        ("bad.txt", "oops"),
    ]);
    let run = |extra: &[&str]| {
        let mut a = vec![
            "fs-release".to_string(),
            "check-sources".into(),
            d.path().display().to_string(),
        ];
        a.extend(extra.iter().map(|s| (*s).to_string()));
        main_with(a)
    };
    let allow = d.path().join("allow.txt").display().to_string();
    let bad = d.path().join("bad.txt").display().to_string();
    assert_eq!(
        run(&["--mode", "block", "--allow", &allow]),
        1,
        "fs-objects from crates.io"
    );
    assert_eq!(
        run(&["--mode", "block"]),
        0,
        "without a list nothing is own by name"
    );
    assert_eq!(run(&["--allow", &bad]), 2);
    assert_eq!(run(&["--allow", "/no/such/file"]), 2);
}
