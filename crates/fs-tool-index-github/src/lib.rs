//! Pattern: Adapter (GitHub behind the traits of the generator: the only crate of the index tool that starts a process).
//!
//! STATE (R2 step 2, heads e1 + e3): the bounded download that hashes ONCE (N17), the `gh` runner and the attestation object. The release objects
//! follow in the head e4; nothing here is wired into a command.

mod attestation;
mod build_pins;
mod capped;
mod collect_error;
mod collected;
mod config;
mod download;
mod extra;
mod fetch_locks;
mod former_slug;
mod gh;
mod gh_attestations;
mod git;
mod locks_dir;
mod old_index_history;
mod prune_step;
mod pruning;
mod releases;
mod run;
mod signer;
mod site_manifest;
mod tag_facts;
mod tag_words;
mod tool_data;
mod write_index;

pub use attestation::{
    check_result, entry_count, listed_count, Checked, Expect, HOSTNAME, OIDC_ISSUER, PREDICATE_TYPE,
};
pub use capped::{copy_capped, Capped};
pub use collect_error::CollectError;
pub use config::config_json;
pub use download::{Downloaded, Downloads, GhDownloader, FETCH_TIME_LIMIT, MAX_CRATE_BYTES};
pub use extra::{proven_extras, ExtraCrateFiles};
pub use fetch_locks::{fetch_locks, write_locks, FetchedLocks};
pub use gh::{Gh, GhRefusal};
pub use gh_attestations::GhAttestations;
pub use git::{Fresh, OriginReader};
pub use locks_dir::read_locks_dir;
pub use old_index_history::GitOldIndex;
pub use prune_step::prune_run;
pub use pruning::{dropped_list, guards, keep_set, Guards, Pruning};
pub use releases::{Collected, GhReleases, Refusal, ORG};
pub use run::{generate_index, IndexRun};
pub use signer::Signer;
pub use site_manifest::{manifest_text, verify_manifest, write_manifest, MANIFEST_NAME};
pub use tool_data::{load_tool_data, SecurityList, ToolData};
pub use write_index::{generate_to_folder, write_files, RunError, Written, SHOWN_REFUSALS};
