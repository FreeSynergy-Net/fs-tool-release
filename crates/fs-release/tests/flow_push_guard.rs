//! Pattern: none (test). `push` publishes a branch only: never `main` or the remote's default branch, whatever `--base` says,
//! and at reach shared never a tag. The remote is a local bare repo.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use fs_release::flow;
use fs_release::lift;
use fs_release::task::run_all;
use fs_release_chain::ctx::{Ctx, Target, Timing};
use fs_release_chain::meta::Reach;
use fs_release_chain::outcome::Stop;
use fs_release_chain::sys::FakeClock;
use support::{git, World};

/// Lifted, approved and tagged on `feat`; returns the head. Everything a push needs holds.
fn ready(w: &World, public_ok: &str) -> String {
    w.flow_setup(public_ok);
    let mut o = w.online_opts();
    o.commit = true;
    let (r, code) = lift::run(&o, &w.runner());
    assert_eq!(code, 0, "{}", r.markdown());
    let head = git(&w.work(), &["rev-parse", "HEAD"]);
    w.approve(&head, "JA");
    git(&w.work(), &["tag", "-a", "v0.0.9", &head, "-m", "v0.0.9"]);
    head
}

fn push(w: &World, target: Target, reach: Reach) -> Result<String, Stop> {
    let (runner, clock) = (w.runner(), FakeClock::default());
    let c = Ctx::new(target, reach, Timing::standard(), &runner, &clock);
    let list = vec![flow::tasks().remove(2)];
    let (records, first) = run_all(&list, &c);
    match first {
        None => Ok(records[0].detail.clone()),
        Some((_, stop)) => Err(stop),
    }
}

fn target(w: &World, branch: &str, base: &str) -> Target {
    let mut t = w.target();
    t.branch = branch.into();
    t.base = base.into();
    t
}

fn remote_head(w: &World, branch: &str) -> String {
    git(&w.remote(), &["rev-parse", &format!("refs/heads/{branch}")])
}

fn assert_red(r: &Result<String, Stop>, want: &str) {
    assert!(
        matches!(r, Err(Stop::Red { line }) if line.contains(want)),
        "expected red with {want:?}, got {r:?}"
    );
}

#[test]
fn main_is_never_pushed_whatever_the_base_says() {
    for (reach, public_ok) in [(Reach::Shared, ""), (Reach::Public, "opus-ja-1")] {
        let w = World::new();
        ready(&w, public_ok);
        let before = remote_head(&w, "main");
        git(&w.work(), &["checkout", "--quiet", "-B", "main"]);
        let r = push(&w, target(&w, "main", "x"), reach);
        assert_eq!(remote_head(&w, "main"), before, "main moved: {r:?}");
        assert_red(&r, "never pushes");
        assert!(!w.remote_has("refs/tags/v0.0.9"));
    }
}

#[test]
fn the_default_branch_of_the_remote_is_never_pushed() {
    let w = World::new();
    ready(&w, "");
    git(&w.work(), &["push", "--quiet", "origin", "main:trunk"]);
    git(&w.remote(), &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    let before = remote_head(&w, "trunk");
    git(&w.work(), &["checkout", "--quiet", "-b", "trunk"]);
    let r = push(&w, target(&w, "trunk", "main"), Reach::Shared);
    assert_eq!(remote_head(&w, "trunk"), before, "trunk moved: {r:?}");
    assert_red(&r, "never pushes");
}

#[test]
fn an_unknown_default_branch_pushes_nothing() {
    let w = World::new();
    ready(&w, "");
    git(&w.remote(), &["symbolic-ref", "HEAD", "refs/heads/gone"]);
    let r = push(&w, target(&w, "feat", "main"), Reach::Shared);
    assert!(!w.remote_has("refs/heads/feat"), "pushed: {r:?}");
    assert_red(&r, "default branch");
}

#[test]
fn other_spellings_of_a_destination_are_refused() {
    let w = World::new();
    ready(&w, "");
    let before = remote_head(&w, "main");
    for branch in ["refs/heads/main", "x:main", "+main", ":main"] {
        let r = push(&w, target(&w, branch, "x"), Reach::Shared);
        assert_red(&r, "never pushes");
        assert_eq!(remote_head(&w, "main"), before);
    }
}

#[test]
fn reach_shared_pushes_no_tag_even_with_follow_tags_configured() {
    let w = World::new();
    ready(&w, "");
    git(&w.work(), &["config", "push.followTags", "true"]);
    push(&w, target(&w, "feat", "main"), Reach::Shared).unwrap();
    assert!(w.remote_has("refs/heads/feat"));
    assert!(!w.remote_has("refs/tags/v0.0.9"), "the tag went along");
}
