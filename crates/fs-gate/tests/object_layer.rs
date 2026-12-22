//! Pattern: Arrange-Act-Assert (the two gate rows of the object layer: a hand-written record handler, a kind in host code).

mod support;

use fs_gate::names::{RepoId, RepoName};
use fs_gate::subject::Repo;
use support::*;

const HAND: &str = "pub struct Mine;\nimpl Mine {\n fn key(&self) -> &'static str { \"recipe.create\" }\n}\npub struct Special;\nimpl Keyed for Special {\n fn key(&self) -> &'static str { \"recipe.scale\" }\n}\n#[cfg(test)]\nmod t { struct T; impl Keyed for T { fn key(&self) -> &str { \"note.delete\" } } }\n";

#[test]
fn a_hand_written_write_handler_is_found_a_special_one_and_a_test_are_not() {
    let dir = one_crate(HAND);
    assert_eq!(
        items("hand-record-handler", &read(&dir, 1)),
        ["recipe.create"]
    );
}

#[test]
fn a_kind_in_host_code_is_found_only_in_the_host_repo() {
    let lib = "pub fn k() -> &'static str { \"person.delete\" }\npub fn ok() -> &'static str { \"unrelated text\" }\n";
    let dir = one_crate(lib);
    assert_eq!(
        items("kind-in-host", &read(&dir, 1)),
        Vec::<String>::new(),
        "another repo"
    );
    let host = Repo::read(
        dir.path(),
        RepoId(2),
        RepoName("o/fs-kernel-object-host".into()),
    )
    .unwrap();
    assert_eq!(items("kind-in-host", &host), ["person.delete"]);
}

#[test]
fn a_crate_that_only_re_exports_is_a_pointer_a_crate_with_code_is_not() {
    let pointer =
        one_crate("//! Pattern: none.\npub use fs_other::*;\npub use fs_other::Thing as Old;\n");
    assert_eq!(items("pointer-crate", &read(&pointer, 1)), ["crate"]);
    let code = one_crate("//! Pattern: none.\npub use fs_other::Thing;\npub fn mine() {}\n");
    assert_eq!(
        items("pointer-crate", &read(&code, 2)),
        Vec::<String>::new()
    );
    let plain = one_crate("use std::fmt;\n");
    assert_eq!(
        items("pointer-crate", &read(&plain, 3)),
        Vec::<String>::new()
    );
}

#[test]
fn a_crate_that_calls_a_data_source_a_source_is_found_a_real_connection_and_a_repository_are_not() {
    let named = |name: &str| {
        let dir = checkout(&[
            ("Cargo.toml", &format!("[package]\nname = \"{name}\"\n")),
            ("src/lib.rs", "//! Pattern: none.\n"),
        ]);
        items("data-source-words", &read(&dir, 1))
    };
    assert_eq!(named("fs-weather-source-metno"), ["crate"]);
    assert_eq!(named("fs-packages-sources"), ["crate"]);
    assert_eq!(
        named("fs-map-connection"),
        ["crate"],
        "connection outside the family"
    );
    for ok in [
        "fs-connection-http",
        "fs-kernel-connection",
        "fs-module-connection",
        "fs-repository-weather",
        "fs-resources",
    ] {
        assert_eq!(named(ok), Vec::<String>::new(), "{ok}");
    }
}
