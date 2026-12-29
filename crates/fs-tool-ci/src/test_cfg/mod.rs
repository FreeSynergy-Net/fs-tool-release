//! Pattern: Command + Specification (the per-repo test cfg: which rustc cfgs a repo may switch on for its test leg, and the refusal of a repo that sets one itself).
//!
//! `fs-ci test-cfg run -- <command>` reads the CLOSED list of the tool (`data/test-cfg.toml`: name, repos), and for a repo the list names it runs the command once per cfg with
//! `--cfg <name>` appended to `RUSTFLAGS`, an own target dir below `RUNNER_TEMP` (or `FS_TEST_CFG_DIR`) and `FS_TEST_CFG=<name>` set (one row of the repo asserts that the cfg is on).
//! An unlisted repo and a tag run are skipped with a `gates-skipped:` line, so the cfg is never on in a release leg. `fs-ci test-cfg clean` is the check leg of EVERY repo: a listed cfg
//! that the repo sets itself (cargo config, `build.rs`, a `rustflags` of a manifest, a workflow) is red, so the fake can never reach a release build.
//! rc 0 = green or skipped, 1 = a finding or a failed command, 2 = bad input or data, 64 = not run (no folder for the own target dir).

mod data;
mod plan;
mod run;
mod scan;

pub use data::{parse, Entry};
pub use plan::{flags, plan, Plan};
pub use run::{run, TestCfgArgs};
pub use scan::findings;
