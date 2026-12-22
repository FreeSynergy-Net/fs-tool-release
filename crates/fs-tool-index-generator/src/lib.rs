//! Pattern: Derived view (read model) - the releases of the source repos are the only truth; the index is a stateless projection of them.
//!
//! Every function is PURE: the side effects (the GitHub API, the downloads, `gh attestation verify`) sit behind the traits [`Releases`],
//! [`Attestations`] and [`CrateFiles`], so the generator is tested with fixtures. The floors of CUT-release-lines section 17.2 are code here,
//! never data; the data lists ([`Lists`]) only say what the floors let them say.
//! STATE (R2 step 1, head (b)): the import path ([`generate_imports`]) and [`compare`] are real; the attested path ([`generate`]) builds rows
//! from the asset facts only (its `.crate` bytes and the `gh` objects come in step 2); nothing is wired into a command and nothing deploys.

mod compare;
mod generate;
mod import;
mod manifest;
mod release;
mod row;

pub use compare::{compare, Comparison};
pub use generate::{generate, Report};
pub use import::{generate_imports, CrateFiles, ImportReport, ImportRow};
pub use manifest::{row_from_crate, sha256_hex};
pub use release::{Asset, Attestations, Lists, Release, Releases, RepoFacts};
pub use row::{path_of, valid_name, Dep, Row};
