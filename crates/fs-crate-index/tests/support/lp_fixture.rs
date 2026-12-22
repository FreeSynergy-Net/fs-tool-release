//! Helpers of the library-plan tests: a fixture workspace (publishable crates, a `publish = false` crate, a tracked lock) and the plan arguments for it.

#![allow(dead_code)]

use std::fs;
use std::path::Path;

use fs_crate_index::library_plan::LibraryPlanArgs;

use crate::support::{ok, run};

pub const LISTED: &str = include_str!("../fixtures/FIXTURE-security-list.toml");
pub const REPO: &str = "fx-plain-repo";

pub fn fixture(dir: &Path, track_lock: bool) {
    let w = |p: &str, t: &str| {
        fs::create_dir_all(dir.join(p).parent().unwrap()).unwrap();
        fs::write(dir.join(p), t).unwrap();
    };
    w(
        "Cargo.toml",
        "[workspace]\nresolver = \"2\"\nmembers = [\"fx-base\", \"fx-top\", \"fx-internal\"]\n",
    );
    let pkg = |name: &str, extra: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\ndescription = \"fixture\"\nlicense = \"MIT\"\n{extra}\n")
    };
    w("fx-base/Cargo.toml", &pkg("fx-base", ""));
    w("fx-base/src/lib.rs", "pub fn base() -> u32 { 1 }\n");
    w(
        "fx-top/Cargo.toml",
        &format!(
            "{}[dependencies]\nfx-base = {{ path = \"../fx-base\", version = \"0.1.0\" }}\n",
            pkg("fx-top", "")
        ),
    );
    w(
        "fx-top/src/lib.rs",
        "pub fn top() -> u32 { fx_base::base() + 1 }\n",
    );
    w(
        "fx-internal/Cargo.toml",
        &pkg("fx-internal", "publish = false"),
    );
    w("fx-internal/src/lib.rs", "");
    w("listed.toml", LISTED);
    ok(&run(dir, "git", &["init", "-q", "-b", "main"], &[]));
    ok(&run(dir, "cargo", &["generate-lockfile", "--offline"], &[]));
    ok(&run(dir, "git", &["add", "."], &[]));
    if !track_lock {
        ok(&run(
            dir,
            "git",
            &["rm", "-q", "--cached", "Cargo.lock"],
            &[],
        ));
    }
    ok(&run(dir, "git", &["commit", "-q", "-m", "fixture"], &[]));
}

pub fn tmp() -> tempfile::TempDir {
    match std::env::var("TEST_TMPDIR") {
        Ok(d) => tempfile::Builder::new()
            .prefix("lp-")
            .tempdir_in(d)
            .unwrap(),
        Err(_) => tempfile::tempdir().unwrap(),
    }
}

pub fn args(dir: &Path) -> LibraryPlanArgs {
    LibraryPlanArgs {
        workspace: dir.into(),
        listed: dir.join("listed.toml"),
        repo: REPO.into(),
        tag: "v0.1.0".into(),
        only: Vec::new(),
    }
}
