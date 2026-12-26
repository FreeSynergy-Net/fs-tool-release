//! Pattern: Command (the repo graph gate of the new core: no circle between repos, and a workspace never sees one of its own crates a second time through the registry).
//!
//! `fs-ci check-repo-graph --repo <name> [--dir <checkout>]` reads `data/repo-graph.toml` of this build (ARCH-core-one-page 4.1, 4.2, 4.2a). A repo whose name has none of the
//! listed prefixes is not judged (rc 0). For a listed repo it judges the manifests and the lock below the checkout; rc 0 = green or not applicable, 1 = a finding, 2 = bad input
//! or an unreadable file. The rules live in `scan` (what a checkout says) and `data` (what the list allows).

mod data;
mod run;
mod scan;

pub use data::{Data, Repo};
pub use run::{run, RepoGraphArgs};
pub use scan::findings;
