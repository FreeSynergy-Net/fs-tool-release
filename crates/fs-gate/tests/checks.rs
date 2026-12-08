//! Pattern: Arrange-Act-Assert (what each check sees: T7 to T10 of the interface review).

mod support;

use support::*;

#[test]
fn bare_primitives_in_public_signatures_of_interface_crates() {
    let dir = checkout(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"c/*\"]\n"),
        ("c/i/Cargo.toml", "[package]\nname = \"fs-interfaces\"\n"),
        (
            "c/i/src/lib.rs",
            "mod shown;\nmod hidden;\npub use shown::S;\npub fn f(name: String) -> bool { true }\n",
        ),
        (
            "c/i/src/shown.rs",
            "pub struct S;\nimpl S { pub fn len(&self) -> usize { 0 }\n pub fn is_on(&self) -> bool { true }\n pub fn take(&self, v: Option<impl Into<String>>) {} pub fn cut(&self, len: usize) {} fn own(&self, n: u8) {} }\n",
        ),
        ("c/i/src/hidden.rs", "pub fn secret(n: u8) {}\n"),
    ]);
    assert_eq!(
        items("bare-primitive", &read(&dir, 1)),
        ["f#name", "f->", "shown::S::take#v"]
    );
}

fn implementor(test: &str) -> tempfile::TempDir {
    let lib = format!(
        "use iface::ModuleRead as Reader;\nstruct X;\nimpl Reader for X {{}}\n#[cfg(test)]\nmod tests {{ use fs_kit::conformance;\n #[test]\n fn t() {{ {test} }} }}\n"
    );
    checkout(&[
        (
            "Cargo.toml",
            "[package]\nname = \"x\"\n[dependencies]\niface = { package = \"fs-interfaces\", version = \"1\" }\n",
        ),
        ("src/lib.rs", &lib),
    ])
}

#[test]
fn a_renamed_trait_counts_and_the_kit_call_is_found_in_tests() {
    let with = implementor("conformance::read(&super::X);");
    assert_eq!(items("extends", &read(&with, 1)), Vec::<String>::new());
    assert_eq!(items("kit-run", &read(&with, 1)), Vec::<String>::new());
    let without = implementor("");
    assert_eq!(items("kit-run", &read(&without, 1)), ["X: ModuleRead"]);
    let none = one_crate("struct X;\nimpl std::fmt::Debug for X {}\n");
    assert_eq!(items("extends", &read(&none, 1)), ["crate"]);
}

#[test]
fn pattern_lines_and_the_frozen_folder() {
    let files = [
        ("Cargo.toml", "[package]\nname = \"x\"\n"),
        ("src/lib.rs", "//! a crate\n/// Pattern: Strategy - ok\npub trait Good {}\n/// text first\n/// Pattern: x\npub trait Late {}\nmod old;\n#[cfg(test)]\nmod t { pub trait InTest {} }\n"),
        ("src/old/a.rs", "//! no line\n"),
    ];
    let dir = checkout(&files);
    assert_eq!(
        items("pattern-line", &read(&dir, 1)),
        ["Late", "crate", "old::a"]
    );
    // sha256 over "a.rs\0<sha256 of the content>\n", as the script computes it
    let hash = "b69ac8540efe4e789776729fb52e9778b8392bf2d545cdefa55f13d43aba20ed";
    std::fs::create_dir_all(dir.path().join("locks")).unwrap();
    std::fs::write(
        dir.path().join("locks/old.sha256"),
        format!("ordner: src/old\nsha256: {hash}\n"),
    )
    .unwrap();
    assert_eq!(items("pattern-line", &read(&dir, 1)), ["Late", "crate"]);
}

#[test]
fn an_own_enum_matched_in_two_files_is_listed_per_item() {
    let mut files = vec![
        ("Cargo.toml", "[package]\nname = \"x\"\n"),
        ("src/lib.rs", "pub enum Kind { A, B }\nenum Solo { A }\nfn s(x: Solo) { match x { Solo::A => {} } }\nmod a;\nmod b;\nfn f(k: Kind, o: Option<u8>) { match k { Kind::A | Kind::B => {} } match o { Option::Some(_) => {} _ => {} } }\n"),
        ("src/a.rs", "impl super::Kind { fn g(&self, o: Option<u8>) -> bool { match o { Option::Some(_) => {} _ => {} } matches!(self, Self::A | Self::B if true) } }\n"),
    ];
    files.push((
        "src/b.rs",
        "fn h(o: Option<u8>) { match o { Option::None => {} _ => {} } }\n",
    ));
    let dir = checkout(&files);
    assert_eq!(
        items("one-decision-place", &read(&dir, 1)),
        ["Kind@a::Kind::g", "Kind@f"]
    );
}

#[cfg(unix)]
#[test]
fn a_linked_manifest_is_not_read_and_its_text_not_shown() {
    use fs_gate::names::{RepoId, RepoName};
    use fs_gate::subject::Repo;
    let secret = checkout(&[("environ", "TOKEN s3cret-value\n")]);
    let member = [
        ("Cargo.toml", "[workspace]\nmembers = [\"m\"]\n"),
        ("m/src/lib.rs", ""),
    ];
    for (files, linked) in [(&[][..], "Cargo.toml"), (&member[..], "m/Cargo.toml")] {
        let dir = checkout(files);
        std::os::unix::fs::symlink(secret.path().join("environ"), dir.path().join(linked)).unwrap();
        let why = Repo::read(dir.path(), RepoId(1), RepoName("o/x".into()))
            .err()
            .expect("could not look")
            .0;
        assert!(why.contains("links are not read"), "{why}");
        assert!(!why.contains("s3cret"), "{why}");
    }
}

/// The workbenches shape: the kit is reached through `pub use <dependency> as <alias>` of the crate itself.
#[test]
fn a_kit_call_through_an_own_reexport_counts() {
    let run = |reexport: &str, call: &str| {
        let lib =
            format!("{reexport}\nuse iface::ModuleRead;\nstruct X;\nimpl ModuleRead for X {{}}\n");
        let test = format!("use x::contract::conformance;\n#[test]\nfn t() {{ {call}; }}\n");
        let dir = checkout(&[
            (
                "Cargo.toml",
                "[package]\nname = \"x\"\n[dependencies]\niface = { package = \"fs-interfaces\", version = \"1\" }\nkit = { package = \"fs-kit\", version = \"1\" }\n",
            ),
            ("src/lib.rs", &lib),
            ("tests/conformance.rs", &test),
        ]);
        items("kit-run", &read(&dir, 1))
    };
    assert_eq!(
        run("pub use kit as contract;", "conformance::read()"),
        Vec::<String>::new()
    );
    assert_eq!(
        run(
            "pub use fs_kit as contract;",
            "x::contract::conformance::read()"
        ),
        Vec::<String>::new()
    );
    // another crate behind the alias, a private alias, another function
    let open = ["X: ModuleRead"];
    assert_eq!(
        run("pub use other as contract;", "conformance::read()"),
        open
    );
    assert_eq!(run("use kit as contract;", "conformance::read()"), open);
    assert_eq!(
        run("pub use kit as contract;", "conformance::write()"),
        open
    );
}

#[test]
fn same_named_enums_stay_apart_and_a_foreign_one_is_not_ours() {
    let dir = checkout(&[
        ("Cargo.toml", "[package]\nname = \"x\"\n[dependencies]\nother = \"1\"\n"),
        ("src/lib.rs", "mod a;\nmod b;\nmod c;\npub enum Error { A, B }\npub enum Skipped { A, B }\nfn f(e: Error, s: Skipped) { match e { Error::A | Error::B => {} } match s { Skipped::A | Skipped::B => {} } }\n"),
        // an own `Kind` each in `a` and `b`, with a test import that must not rename `b`'s
        ("src/a.rs", "pub enum Kind { A, B }\nfn f(k: Kind) { match k { Kind::A | Kind::B => {} } }\n"),
        ("src/b.rs", "pub enum Kind { A, B }\nfn f(k: Kind) { match k { Kind::A | Kind::B => {} } }\n#[cfg(test)]\nmod t { use other::Kind; }\n"),
        // foreign `Error` by path and by import, own `Skipped` by import, own `a::Kind` by path
        ("src/c.rs", "use other::Error;\nuse crate::Skipped as S;\nfn f(e: Error, s: S) { match e { Error::X | Error::Y => {} } match e2() { other::Error::X | other::Error::Y => {} std::Error::A | std::Error::B => {} ::x::Error::A | ::x::Error::B => {} } match s { S::A | S::B => {} } }\nfn g(k: crate::a::Kind) { match k { crate::a::Kind::A | crate::a::Kind::B => {} } }\nfn h(k: crate::b::Kind) { match k { crate::b::Kind::A | crate::b::Kind::B => {} } }\n"),
    ]);
    assert_eq!(
        items("one-decision-place", &read(&dir, 1)),
        [
            "a::Kind@a::f",
            "a::Kind@c::g",
            "b::Kind@b::f",
            "b::Kind@c::h"
        ]
    );
}

#[test]
fn an_own_error_is_found_unless_the_profile_excuses_it() {
    let dir = checkout(&[
        ("Cargo.toml", "[package]\nname = \"x\"\n"),
        ("src/lib.rs", "mod a;\nmod error;\npub use error::Error;\nfn f(e: Error) { match e { Error::A | Error::B => {} } }\n"),
        ("src/error.rs", "pub enum Error { A, B }\n"),
        ("src/a.rs", "use super::*;\nfn g(e: Error) { match e { Error::A | Error::B => {} } }\n"),
    ]);
    assert_eq!(
        items("one-decision-place", &read(&dir, 1)),
        ["error::Error@a::g", "error::Error@f"]
    );
}
