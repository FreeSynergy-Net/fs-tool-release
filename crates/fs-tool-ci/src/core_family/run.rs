//! Pattern: Command (the arguments and the run of `check-core-family`).

use std::path::PathBuf;

use clap::Args;

use super::data::Data;
use super::scan::{findings, lock_missing};

/// Arguments of `check-core-family`.
#[derive(Args, Debug, Clone)]
pub struct CoreFamilyArgs {
    /// The repository name (`fs-core-types`); only the listed families are judged.
    #[arg(long)]
    pub repo: String,
    /// The checkout.
    #[arg(long, default_value = ".")]
    pub dir: PathBuf,
}

/// The ref a patch-mode run must be on: the step `Patch by sha` sets the mode on `unreviewed/*` branches only.
const PATCH_REF: &str = "refs/heads/unreviewed/";

/// Runs the gate; patch mode is read from `FS_CI_PATCH_MODE` (set by the step `Patch by sha` on `unreviewed/*` branches only) and the ref from `GITHUB_REF`.
#[must_use]
pub fn run(a: &CoreFamilyArgs) -> i32 {
    let patch = std::env::var("FS_CI_PATCH_MODE").is_ok_and(|v| v == "1");
    let git_ref = std::env::var("GITHUB_REF").unwrap_or_default();
    run_with(a, patch, &git_ref)
}

/// Runs the gate. In patch mode (`patch_mode`) a checkout WITHOUT `Cargo.lock` is not judged: the step `Patch by sha` took the tracked lock away
/// (it cannot hold the patched sources), and the gate reads the whole tree through the lock. The landing head carries no `.fs/ci-patch.toml`, keeps its
/// lock and runs the gate in full; a patch-mode checkout WITH a lock is judged as always. Patch mode on any ref but `refs/heads/unreviewed/*` (main,
/// a tag, no ref at all) is refused with exit 2: the skip never rests on the variable alone.
#[must_use]
pub fn run_with(a: &CoreFamilyArgs, patch_mode: bool, git_ref: &str) -> i32 {
    if patch_mode && !git_ref.starts_with(PATCH_REF) {
        eprintln!(
            "check-core-family: FS_CI_PATCH_MODE=1 outside an unreviewed/* branch (GITHUB_REF='{git_ref}'): the gate is not skipped, it is refused"
        );
        return 2;
    }
    let data = match Data::shipped() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("check-core-family: {e}");
            return 2;
        }
    };
    if !data.applies(&a.repo) {
        println!(
            "core-family: {} is not a repo of the new core: not judged",
            a.repo
        );
        return 0;
    }
    if patch_mode && lock_missing(&a.dir) {
        println!(
            "core-family: {}: patch mode and no Cargo.lock (the step Patch by sha dropped it): not judged here; the landing head has its lock and runs this gate",
            a.repo
        );
        return 0;
    }
    match findings(&data, &a.dir, &a.repo) {
        Err(e) => {
            eprintln!("check-core-family: cannot read {e}");
            2
        }
        Ok(f) if f.is_empty() => {
            if lock_missing(&a.dir) && data.lock_may_be_pending(&a.repo) {
                println!("core-family: note: lock pending: neighbours unreleased (a dependency names a registry and there is no Cargo.lock yet); a lock-only head follows the release");
            }
            println!(
                "core-family: {}: no crate of the old families in the crate tree",
                a.repo
            );
            0
        }
        Ok(f) => {
            for line in &f {
                if line.starts_with(super::kind::MARK) {
                    println!("core-family: red: {line}");
                } else {
                    println!("core-family: red: {line} (a repo of the new core holds no fs-kernel-* and no fs-lib-* crate)");
                }
            }
            1
        }
    }
}
