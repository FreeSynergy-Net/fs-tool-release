//! Pattern: none (module list and re-exports of the blueprint library: model, check, rules, error codes and messages).
//!
//! `fs-blueprint` (ADR 0099 addendum 2026-11-18): the blueprint `scaffold.toml` (schema 2 only) as a checked value object and the check of it.
//! S1 of the plan: model and check. S2: the generator core (`emit`: artifacts, slots, head lines, `generate`, drift `check`, `write`). Findings are codes with parameters; the sentences are messages in de and en.

pub mod catalog_file;
pub mod check;
pub mod check_ci;
pub mod check_data;
pub mod check_exc;
mod check_fill;
pub mod check_front;
pub mod check_layout;
pub mod check_nested;
mod check_recommended;
pub mod check_settings;
pub mod check_types;
pub mod cli;
mod cli_commands;
pub mod cli_fmt;
pub mod cli_frontend;
pub mod cli_new;
pub mod cli_package;
mod cli_package_words;
mod cli_standalone;
pub mod emit;
pub mod error;
pub mod fmt_order;
pub mod form;
pub mod kit;
pub mod load;
pub mod messages;
pub mod mf2;
pub mod model;
pub mod module_commands;
mod module_commands_fields;
mod module_kinds;
mod module_kinds_fields;
pub mod msi_upgrade;
pub mod package_bundle;
pub mod package_frontend;
pub mod package_module;
pub mod package_msi;
mod package_road;
pub mod package_rpm;
pub mod package_set;
mod package_settings;
mod package_texts;
pub mod pinned_kinds;
pub mod release_args;
pub mod repo_fs;
pub mod repo_tags;
pub mod rpm_spec;
pub mod rules;
pub mod sink;
pub mod verified;

pub use catalog_file::FileCatalog;
pub use check::{check, check_source};
pub use emit::{generate, Artifact, Class};
pub use error::{Coded, Report, CODES};
pub use kit::{BundleInfo, Kind, KitCatalog, ModuleInfo, ModuleSource, RepoView};
pub use model::{Blueprint, SCHEMA};
pub use repo_fs::FsRepo;
pub use repo_tags::{GitRemote, RepoTags, TagSource};
pub use rules::{Mode, Rule, Rules};
pub use verified::{verify, Verified};
