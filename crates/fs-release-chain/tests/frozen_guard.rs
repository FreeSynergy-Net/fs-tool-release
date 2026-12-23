//! Pattern: Arrange-Act-Assert (the step `frozen-repo` against a real git repo: the diff is read from the merge base, a frozen repo that pins is refused, an unreadable diff is a refusal).

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::runner::{self, Call};
use fs_release_chain::Outcome;
use landing::{ready, target};
use support::{git, World};

fn frozen_step(w: &World, sha: &str, repo: &str) -> Outcome {
    frozen_step_on(w, sha, repo, "main")
}

fn frozen_step_on(w: &World, sha: &str, repo: &str, base: &str) -> Outcome {
    let mut t = target(w, sha, true);
    t.slug = format!("FreeSynergy-Net/{repo}");
    t.base = base.into();
    let runner = w.runner();
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let ctx = Ctx::new(t, Reach::Local, Timing::standard(), &runner, &w.clock);
    let call = Call {
        id: "frozen-repo".to_string(),
        command: "frozen-repo".to_string(),
    };
    runner::execute_calls(&ctx, &ledger, &[call])
}

/// A head on top of `ready()` that adds a dependency to the crate.
fn with_dependency() -> (World, String) {
    let (w, _) = ready();
    let work = w.work();
    fs::write(
        work.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.0.9\"\n\n[dependencies]\nfs-kernel-types = \"0.2.5\"\n",
    )
    .unwrap();
    git(&work, &["commit", "--quiet", "-am", "pin"]);
    let sha = git(&work, &["rev-parse", "HEAD"]);
    (w, sha)
}

#[test]
fn a_frozen_repo_with_a_pin_is_refused_and_a_free_one_is_not() {
    let (w, sha) = with_dependency();
    let o = frozen_step(&w, &sha, "fs-module-movie");
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(
        o.line().contains("frozen") && o.line().contains("a pin"),
        "{}",
        o.line()
    );
    let free = frozen_step(&w, &sha, "fs-module-vault");
    assert!(matches!(free, Outcome::Done { .. }), "{}", free.line());
}

#[test]
fn a_frozen_repo_with_a_plain_fix_lands() {
    let (w, _) = ready();
    let work = w.work();
    fs::write(
        work.join("CHANGELOG.md"),
        "# Changelog\n\n## 0.0.9\n- fixed\n",
    )
    .unwrap();
    git(&work, &["commit", "--quiet", "-am", "fix"]);
    let sha = git(&work, &["rev-parse", "HEAD"]);
    // the fixture adds Cargo.toml against main without a dependency: no pin, no rename
    let o = frozen_step(&w, &sha, "fs-module-movie");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
}

#[test]
fn a_diff_that_git_cannot_make_is_refused() {
    let (w, sha) = ready();
    let o = frozen_step_on(&w, &sha, "fs-module-movie", "no-such-branch");
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains("fail closed"), "{}", o.line());
}
