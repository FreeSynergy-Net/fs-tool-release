//! Pattern: Adapter (our guards around the `reg-index` library; the index format itself is not ours).
//!
//! PULL path (ADR 0093, decision of the strategy: no secret, no right across repos): a workflow IN the registry repo `FreeSynergy-Net/fs-crates`
//! (template: `templates/fs-crates/`) runs on a schedule. Job 1 (`contents: read`) calls `scan`: `git ls-remote --tags` of the repos on the allow list,
//! checks, `cargo package --locked`, semver gate with `--baseline-root` on the newest `.crate` of the own checkout. Job 2 (`contents: write`) calls
//! `apply`: only the entries (`publish` per crate, dependency order) and one push; the tool comes from its own job (no source repo, no cache) and job 2 checks its sha256.
//! The only cargo call in job 2 is `cargo metadata --no-deps` of `reg-index` inside the unpacked `.crate`, with a fixed toolchain. HONEST: the CONTENT of the `.crate` files is decided
//! by the code that runs in job 1 (the build scripts of the source crates and of their dependencies run during `cargo package`); `apply` cannot check it.
//!
//! Guards (threat model: protects against MISTAKES, not against someone who can change workflow, toolchain or scripts; whoever can write
//! to the registry repo can swap crates, the checksum lies in the same repo):
//! - source repo on the allow list; the tag is annotated; the tag commit is on `main` of the source repo; tag = version of every package;
//! - a version already in the index is never replaced; a tag that moved after its entry is reported red and entered again never (the tag commit is in the commit message);
//! - `config.json` of the registry exists and its `dl` leads to exactly the place where the `.crate` is stored;
//! - features with `dep:` or `?/` are written in index format v2 (`features2`, `v: 2`).

// The allow list has its own crate (the release chain reads it too); the old module paths stay.
pub use fs_tool_allow_list::{allow, skip, skip_package};
pub mod apply;
pub mod ci;
pub mod ci_job;
pub mod cli;
pub mod dep_minimum;
pub mod features;
pub mod finding;
pub mod guard;
pub mod library_plan;
pub mod lock;
mod manifest;
mod manifest_lints;
pub mod plan;
pub mod publish;
pub mod scan;
pub mod semver;
mod skip_pointer;
pub mod skip_run;
pub mod step;
pub mod wait;
pub mod waiver;
pub mod yank;

pub use allow::{list_tags, parse_allow, parse_allow_file, Allow, Source};
pub use apply::{apply, ApplyArgs};
pub use cli::main_with;
pub use guard::{index_file, split_v2, version_of_ref};
pub use publish::{check_dl, lock_tracked, package, publish, PublishArgs};
pub use scan::{scan, ScanArgs};
pub use semver::{gate, gate_skipping, gate_with, Outcome, SemverArgs};
pub use skip::{CheckedIn, Reason, SemverSkip};
pub use skip_package::PackageSkip;
pub use skip_run::SkipRun;
pub use wait::{wait, WaitArgs};
pub use yank::{check_line, check_lines, yank, CheckLinesArgs, YankArgs};
