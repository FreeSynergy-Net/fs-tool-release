//! Pattern: none (module list of `fs-tool-ci`).
//!
//! `fs-tool-ci` (binary `fs-ci`) is the CI half of the tool: the commands a caller workflow or an action runs (the gates, the platform checks, the pin chain gate, the
//! address wave, `repo-init`, the text packs). It depends on `fs-tool-sys` and on none of `fs-release-chain`, `fs-crate-index`, `fs-tool-index-*` (S2 of
//! PAPER-tool-split). The release half (`fs-release`: lift, flow, index) depends on this crate, never the other way round.

pub mod address;
pub mod approval;
pub mod ci_cancel;
pub mod ci_tools;
pub mod cli;
pub mod core_family;
pub mod crate_names;
pub mod english_names;
pub mod gate;
pub mod isolation;
pub mod neutral;
pub mod old_url_count;
pub mod pin_chain;
mod pin_chain_text;
pub mod pin_deps;
pub mod platform_all;
pub mod platform_check;
pub mod platforms;
pub mod pointers;
pub mod program_code;
mod release_path;
pub mod repo_graph;
pub mod repo_init;
mod repo_init_git;
mod repo_init_module;
pub mod retired_count;
pub mod run_gates;
pub mod sources;
pub mod task;
pub mod texts_fold;
pub mod texts_pack;
pub mod wasm_check;
