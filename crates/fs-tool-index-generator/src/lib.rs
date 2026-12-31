//! Pattern: Derived view (read model) - the releases of the source repos are the only truth; the index is a stateless projection of them.
//!
//! Every function is PURE: the side effects (the GitHub API, the downloads, `gh attestation verify`) sit behind the traits [`Releases`],
//! [`Attestations`] and [`CrateFiles`], so the generator is tested with fixtures. The floors of CUT-release-lines section 17.2 are code here,
//! never data; the data lists ([`Lists`]) only say what the floors let them say.
//! STATE (R2 step 1, head (b)): the import path ([`generate_imports`]) and [`compare`] are real; the attested path ([`generate`]) builds rows
//! from the asset facts only (its `.crate` bytes and the `gh` objects come in step 2); nothing is wired into a command and nothing deploys.

mod additions_file;
mod class;
mod combine;
mod compare;
mod crate_dir;
mod data_lists;
mod dropped;
mod extra_file;
mod former_names;
mod gaps;
mod generate;
mod import;
mod import_file;
mod manifest;
mod prune;
mod release;
mod row;

pub use additions_file::{
    check_attested, check_attested_origin, parse_additions_file, render_additions_file, Additions,
    AttestedRow,
};
pub use class::{class_file, import_triples, Class};
pub use combine::combine;
pub use compare::{compare, compare_expecting, compare_pruned, Comparison, Expected};
pub use crate_dir::{read_index_dir, CrateDir};
pub use data_lists::{
    parse_accepted_workflows, parse_allowed_registries, parse_pinned_owners,
    parse_registry_address, parse_skips, parse_transfers, AcceptedWorkflow, PinnedOwner,
    RegistryAddresses, SIGNER_ORG,
};
pub use dropped::{parse_dropped_file, render_dropped_file, DroppedRow};
pub use extra_file::{check_extra, ExtraRow, OldIndexHistory};
pub use former_names::{parse_former_names, FormerNames, FormerRepo};
pub use gaps::version_gaps;
pub use generate::{generate, Report};
pub use import::{generate_imports, CrateFiles, ImportReport, ImportRow};
pub use import_file::{
    import_list_from_index, parse_import_file, parse_yanks_file, render_import_file,
    render_yanks_file, rows_of_index, yanks_from_index,
};
pub use manifest::{row_from_crate, same_registry, sha256_hex};
pub use prune::{newest, prune, Locked};
pub use release::{
    Asset, Attestations, ListedVersion, Lists, Release, Releases, RepoFacts, SecurityNames,
    Transfer,
};
pub use row::{path_of, valid_name, Dep, Row};
