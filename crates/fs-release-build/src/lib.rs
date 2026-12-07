//! Pattern: Strategy + Registry, run by a Template method – every axis of a build (toolchain, work, packager, link
//! mode, signer, destination, provenance) is a trait with objects in a registry; the plan and the stages only ever
//! talk to the traits.
//!
//! The rule this crate exists for: a new target format or a new destination is ONE new object and ONE registry
//! entry. [`plan::reconcile`] and the stages never change for it, and they contain no `match` over a platform or format.
//!
//! The three commands on top (thin, in the `fs-release` binary):
//! `plan` = [`plan::reconcile`] printed as a CI matrix · `build --cell C` = the [`stage::STAGES`] for one cell ·
//! `record` = the receipts of the cells into the catalog ([`SoftwareCatalog::record`](fs_kernel_catalogs::software::SoftwareCatalog::record)).
//!
//! Deliberately NOT here: the release chain (gates, tag, push: `fs-release-chain`), any concrete toolchain or
//! packager (one small crate each, behind these traits), keys (behind [`fs_kernel_signing::Signer`]), the catalog's file format.

pub mod bench;
pub mod destination;
pub mod link;
pub mod packager;
pub mod plan;
pub mod provenance;
pub mod stage;
pub mod target;
pub mod toolchain;
pub mod work;
pub mod workshop;
