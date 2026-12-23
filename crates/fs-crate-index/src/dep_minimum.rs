//! Pattern: Guard (a crate is not entered into the index while an own dependency it asks for is not in the index yet: the minimum of every internal dependency must be satisfied by a live version that is already there).
//!
//! Cargo resolves a dependency of our registry in the same index; a line whose dependency has no version at or above the asked minimum cannot be resolved by anybody
//! (a per-crate release of a crate whose dependency was bumped in the same wave, but not released yet). The check runs before the index line is committed; a dependency
//! on another registry (crates.io, `registry` set) and a dev-dependency are not asked.

use std::path::Path;

use anyhow::{bail, Result};

use crate::guard::index_file;

/// The live versions of `name` in the index of `registry_dir` (empty when the crate has no index file).
fn live_versions(registry_dir: &Path, name: &str) -> Vec<semver::Version> {
    let Ok(text) = std::fs::read_to_string(registry_dir.join(index_file(name))) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| serde_json::from_str::<reg_index::IndexPackage>(l).ok())
        .filter(|p| !p.yanked)
        .map(|p| p.vers)
        .collect()
}

/// The index of `registry_dir` holds a live version of `name` that satisfies `req` (the question of the scan before it plans a unit).
pub(crate) fn satisfied(registry_dir: &Path, name: &str, req: &semver::VersionReq) -> bool {
    live_versions(registry_dir, name)
        .iter()
        .any(|v| req.matches(v))
}

/// Every internal dependency of `pkg` has a live version that satisfies its requirement in the index.
///
/// # Errors
/// The first dependency whose minimum is not in the index (named with the requirement and the versions that are).
pub fn check_minimums(registry_dir: &Path, pkg: &reg_index::IndexPackage) -> Result<()> {
    for d in &pkg.deps {
        if d.registry.is_some() || matches!(d.kind, reg_index::DependencyKind::Development) {
            continue;
        }
        let real = d.package.as_deref().unwrap_or(&d.name);
        let have = live_versions(registry_dir, real);
        if !have.iter().any(|v| d.req.matches(v)) {
            let shown = if have.is_empty() {
                "none".to_string()
            } else {
                have.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            bail!(
                "{} {}: the dependency `{real}` asks `{}`, but the index holds no live version of it that satisfies that (has: {shown}): release `{real}` first (dependency-minimum)",
                pkg.name,
                pkg.vers,
                d.req
            );
        }
    }
    Ok(())
}
