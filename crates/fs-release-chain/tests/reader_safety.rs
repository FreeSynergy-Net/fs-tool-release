//! Pattern: Arrange-Act-Assert (the safety rules of the GitHub reader cache and gate: one path one file, a delay is a halt).

use std::cell::Cell;

use fs_release_chain::outcome::Stop;
use fs_release_chain::reader::{Cached, Gated, ReaderProfile, Request, Source};

#[allow(dead_code)]
mod reader_fake;
#[allow(unused_imports)]
use reader_fake::{not_modified, ok, Fake, Fixed, FINISHED, RUNNING, RUNS};

fn profile() -> ReaderProfile {
    ReaderProfile::standard()
}

#[test]
fn two_paths_that_differ_only_by_a_slash_or_an_underscore_never_share_an_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(1_000)), Fake::default());
    fake.answers
        .borrow_mut()
        .extend([ok("slash", "\"s\"", 900), ok("underscore", "\"u\"", 899)]);
    let cached = Cached {
        inner: &fake,
        dir: dir.path().to_path_buf(),
        profile: &p,
        wall: &wall,
    };
    let a = cached
        .get(&Request::of("repos/o/n/git/ref/heads/a/b"), None)
        .unwrap();
    let b = cached
        .get(&Request::of("repos/o/n/git/ref/heads/a_b"), None)
        .unwrap();
    assert_eq!((a.body.as_str(), b.body.as_str()), ("slash", "underscore"));
    assert_eq!(
        fake.calls.get(),
        2,
        "the second path was a miss, not the first path's answer"
    );
}

#[test]
fn a_file_that_belongs_to_another_path_is_a_miss() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(1_000)), Fake::default());
    fake.answers.borrow_mut().extend([
        ok("A", "\"a\"", 900),
        ok("B", "\"b\"", 899),
        ok("C", "\"c\"", 898),
    ]);
    let cached = Cached {
        inner: &fake,
        dir: dir.path().to_path_buf(),
        profile: &p,
        wall: &wall,
    };
    cached.get(&Request::of("repos/o/n/x1"), None).unwrap();
    // forge a collision: the file of x1 is renamed to the name x2 would use
    let files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();
    assert_eq!(files.len(), 1);
    let x1 = files[0].path();
    let forged = std::fs::read_to_string(&x1).unwrap();
    cached.get(&Request::of("repos/o/n/x2"), None).unwrap();
    let x2 = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|f| f.path())
        .find(|f| *f != x1)
        .unwrap();
    std::fs::write(&x2, forged).unwrap();
    wall.0.set(1_001);
    let b = cached.get(&Request::of("repos/o/n/x2"), None).unwrap();
    assert_eq!(
        b.body, "C",
        "the file of x1 under the name of x2 is a miss: a real call answered"
    );
}

#[test]
fn a_delayed_read_is_a_halt_with_retry_after_never_a_red_check() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(9_000)), Fake::default());
    fake.answers.borrow_mut().push_back(ok("a", "\"a\"", 10));
    let gated = Gated {
        inner: &fake,
        dir: dir.path().to_path_buf(),
        profile: &p,
        wall: &wall,
    };
    gated.get(&Request::of("repos/o/n/a"), None).unwrap();
    match gated.get(&Request::of("repos/o/n/b"), None) {
        Err(Stop::Halt { reason, needs }) => {
            assert_eq!(reason, "github-budget");
            assert!(needs.contains("retry-after=1000"), "{needs}");
        }
        other => panic!("expected a halt, got {other:?}"),
    }
}
