//! Pattern: Command (the family gate of the new core repos: no crate of the old families `fs-kernel-*` and `fs-lib-*` anywhere in the crate tree).
//!
//! `fs-ci check-core-family --repo <name> [--dir <checkout>]` reads `data/core-family.toml` of this build. A repo whose name has none of the listed prefixes is not judged
//! (rc 0). For a listed repo every `Cargo.toml` (package name, every dependency table at any target, the key and the `package` rename) and every `Cargo.lock` package
//! below the checkout is read; a name that starts with a denied prefix is a finding. rc 0 = green or not applicable, 1 = a finding, 2 = bad input or an unreadable file.

mod data;
mod kind;
mod run;
mod scan;

pub use data::{Data, Kind};
pub use run::{run, run_with, CoreFamilyArgs};
pub use scan::{findings, lock_missing};
