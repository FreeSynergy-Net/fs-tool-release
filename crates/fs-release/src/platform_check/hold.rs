//! Pattern: Specification (the list of the crates that must compile for a target, and the ratchet over it: a crate leaves only with a reason line; the Memento is the list of `origin/main`).

use fs_gate::ratchet::{Loosening, Ratchet};
use serde::Deserialize;

/// The list shipped with this revision of fs-release (never taken from the caller).
pub const EMBEDDED: &str = include_str!("../../../../data/ios-green.toml");
/// Where the list lies in the checkout of fs-release (for the ratchet against `origin/main`).
pub const LIST_PATH: &str = "data/ios-green.toml";

/// The listed crates of one repository.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub repo: String,
    #[serde(default)]
    pub repository_id: u64,
    pub crates: Vec<String>,
}

/// A crate that left the list, and why.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Left {
    pub repo: String,
    #[serde(rename = "crate")]
    pub name: String,
    pub reason: String,
}

/// The whole list file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldList {
    pub target: String,
    #[serde(default)]
    pub repo: Vec<Entry>,
    #[serde(default)]
    pub left: Vec<Left>,
}

impl HoldList {
    /// Parses a list text.
    ///
    /// # Errors
    /// The text is not valid TOML of the list.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// The crates this repository must keep green (by id or by `OWNER/NAME`, so a rename does not let it out).
    #[must_use]
    pub fn crates_of(&self, id: u64, repo: &str) -> Vec<String> {
        self.repo
            .iter()
            .filter(|e| (id != 0 && e.repository_id == id) || e.repo == repo)
            .flat_map(|e| e.crates.clone())
            .collect()
    }

    fn holds(&self, of: &Entry, name: &str) -> bool {
        self.crates_of(of.repository_id, &of.repo)
            .iter()
            .any(|c| c == name)
    }
}

/// The ratchet: every line says why `new` lets something go without saying why. A reason line names the repo as the list of `base` does.
#[must_use]
pub fn ratchet(base: &HoldList, new: &HoldList) -> Vec<String> {
    let mut out = Vec::new();
    if base.target != new.target {
        out.push(format!("target {} became {}", base.target, new.target));
    }
    let reasoned = |repo: &str, name: &str| {
        new.left
            .iter()
            .any(|l| l.repo == repo && l.name == name && !l.reason.trim().is_empty())
    };
    for e in &base.repo {
        for c in &e.crates {
            if !new.holds(e, c) && !reasoned(&e.repo, c) {
                out.push(format!(
                    "{} {c}: left the list without a [[left]] line with a reason",
                    e.repo
                ));
            }
        }
    }
    for l in &base.left {
        let listed = new.crates_of(0, &l.repo).contains(&l.name);
        if !listed && !reasoned(&l.repo, &l.name) {
            out.push(format!(
                "{} {}: its [[left]] reason line was removed",
                l.repo, l.name
            ));
        }
    }
    for l in &new.left {
        if l.reason.trim().is_empty() {
            out.push(format!("{} {}: [[left]] without a reason", l.repo, l.name));
        }
        if new.crates_of(0, &l.repo).contains(&l.name) {
            out.push(format!(
                "{} {}: listed and [[left]] at once",
                l.repo, l.name
            ));
        }
    }
    out
}

impl Ratchet for HoldList {
    fn loosened_since(&self, base: &Self) -> Vec<Loosening> {
        ratchet(base, self).into_iter().map(Loosening).collect()
    }
}
