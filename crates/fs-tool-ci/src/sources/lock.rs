//! Pattern: Specification (gate 1: one version and one source per own crate, the source is the registry `freesynergy`; the lock is read by the crate `cargo-lock`).

use std::collections::BTreeMap;
use std::path::Path;

use cargo_lock::Lockfile;

use super::model::{is_own_url, norm_registry, Finding, Gate, REGISTRY};
use super::own::{crates_io_exception, Own};

/// Findings of the lock `file` (name used in the message).
pub(crate) fn check_lock(lock: &Path, file: &str, own: &Own) -> Vec<Finding> {
    let lf = match Lockfile::load(lock) {
        Ok(l) => l,
        Err(e) => {
            return vec![Finding::new(
                Gate::Lock,
                file,
                format!("the lock cannot be read: {e}"),
            )]
        }
    };
    // name -> (versions, sources) of the packages that come from a source (workspace members have none)
    let mut seen: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for p in &lf.packages {
        let Some(src) = &p.source else { continue };
        let src = src.to_string();
        // own: by the allow list, by an own git URL, or because it comes from our registry (never by the name prefix)
        let is_own = own.is_name(p.name.as_str()) || is_own_url(&src) || is_registry(&src);
        if !is_own
            || p.name.as_str().starts_with("blinc")
            || crates_io_exception(p.name.as_str(), &src)
        {
            continue;
        }
        let e = seen.entry(p.name.as_str().to_string()).or_default();
        push_new(&mut e.0, p.version.to_string());
        push_new(&mut e.1, src);
    }
    let mut out = Vec::new();
    for (name, (versions, sources)) in seen {
        if versions.len() > 1 {
            out.push(Finding::new(
                Gate::Lock,
                file,
                format!(
                    "`{name}` in {} versions ({}): one version per own crate",
                    versions.len(),
                    versions.join(", ")
                ),
            ));
        }
        if sources.len() > 1 {
            out.push(Finding::new(
                Gate::Lock,
                file,
                format!(
                    "`{name}` from {} sources ({}): one source per own crate",
                    sources.len(),
                    sources.join(", ")
                ),
            ));
        }
        for s in &sources {
            if !is_registry(s) && !patch_mode_git(s) {
                out.push(Finding::new(
                    Gate::Lock,
                    file,
                    format!("`{name}` comes from `{s}`, not from the registry `freesynergy`"),
                ));
            }
        }
    }
    out
}

fn push_new(v: &mut Vec<String>, s: String) {
    if !v.contains(&s) {
        v.push(s);
    }
}

fn is_registry(src: &str) -> bool {
    ["registry+", "sparse+"]
        .iter()
        .find_map(|p| src.strip_prefix(p))
        .is_some_and(|u| norm_registry(u) == REGISTRY)
}

/// Patch mode (the check workflow step `Patch by sha` sets `FS_CI_PATCH_MODE=1` on `unreviewed/*` branches only): an own crate may come from a git source of the org
/// (`git+https://github.com/FreeSynergy-Net/<repo>?rev=<sha>#<sha>`); the step already proved that the sha is on a branch of that repo. Main and tags never run in this mode.
fn patch_mode_git(src: &str) -> bool {
    std::env::var("FS_CI_PATCH_MODE").is_ok_and(|v| v == "1")
        && src.starts_with("git+https://github.com/FreeSynergy-Net/")
}
