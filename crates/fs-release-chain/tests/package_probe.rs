//! `package-probe`: a module release caller makes the head pack before anything is landed or tagged.

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::runner::{self, Call};
use fs_release_chain::Outcome;
use landing::{ready, target};
use support::{git, World};

const CALLER: &str =
    "on: push\njobs:\n  release:\n    with:\n      kind: module\n      name: demo\n";

fn probe(w: &World, sha: &str) -> Outcome {
    let t = target(w, sha, true);
    let runner = w.runner();
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let ctx = Ctx::new(t, Reach::Local, Timing::standard(), &runner, &w.clock);
    let call = Call {
        id: "package-probe".to_string(),
        command: "package-probe".to_string(),
    };
    runner::execute_calls(&ctx, &ledger, &[call])
}

/// A head with a module release caller, and a `fs-blueprint` that ends with `code`.
fn module(code: i32) -> (World, String) {
    let (w, _) = ready();
    let work = w.work();
    fs::create_dir_all(work.join(".github/workflows")).unwrap();
    fs::write(work.join(".github/workflows/release.yml"), CALLER).unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "release caller"]);
    let fake = w.root().join("bin/fs-blueprint");
    let script = format!(
        "#!/bin/sh\ntest -f .github/workflows/release.yml || exit 9\necho 'error: settings-missing' >&2\nexit {code}\n"
    );
    fs::write(&fake, script).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let sha = git(&work, &["rev-parse", "HEAD"]);
    (w, sha)
}

#[test]
fn a_repo_without_a_release_caller_is_not_packed() {
    let (w, sha) = ready();
    let o = probe(&w, &sha);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
}

#[test]
fn a_module_that_packs_passes() {
    let (w, sha) = module(0);
    let o = probe(&w, &sha);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
}

#[test]
fn a_module_that_does_not_pack_is_red() {
    let (w, sha) = module(1);
    let o = probe(&w, &sha);
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains("settings-missing"), "{}", o.line());
}
