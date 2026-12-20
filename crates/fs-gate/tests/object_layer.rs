//! Pattern: Arrange-Act-Assert (the two gate rows of the object layer: a hand-written record handler, a kind in host code).

mod support;

use fs_gate::names::{RepoId, RepoName};
use fs_gate::subject::Repo;
use support::*;

const HAND: &str = "pub struct Mine;\nimpl Handler<S> for Mine {\n fn key(&self) -> &'static str { \"recipe.create\" }\n}\npub struct Special;\nimpl Handler<S> for Special {\n fn key(&self) -> &'static str { \"recipe.scale\" }\n}\n#[cfg(test)]\nmod t { struct T; impl Handler<S> for T { fn key(&self) -> &str { \"note.delete\" } } }\n";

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
