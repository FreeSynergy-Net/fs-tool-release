//! Pattern: Value object (the repo list of the new core: layers, owned crates, what a repo may use).

use std::collections::BTreeSet;

use serde::Deserialize;

/// The list as shipped with this build.
const SHIPPED: &str = include_str!("../../../../data/repo-graph.toml");

/// One repo of the list.
#[derive(Debug, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Repo {
    /// The repo name (`fs-core-object`).
    pub name: String,
    /// The layer, lowest first; a repo uses repos of a strictly lower layer only.
    pub layer: u32,
    /// Crates of this repo whose name is not `<repo>` or `<repo>-<part>`.
    #[serde(default)]
    pub crates: Vec<String>,
    /// When set, the repo uses only these repos (and the lowest).
    #[serde(default)]
    pub only: Option<Vec<String>>,
}

/// The data file.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    /// The lowest repo: every repo may use it.
    pub lowest: String,
    /// Repo name prefixes the rule judges; a crate with such a name that no repo owns is a finding.
    pub repo_prefixes: Vec<String>,
    /// The repos.
    pub repo: Vec<Repo>,
}

impl Data {
    /// The list of this build.
    ///
    /// # Errors
    /// The text of the parse or shape error.
    pub fn shipped() -> Result<Self, String> {
        Self::parse(SHIPPED)
    }

    /// Parses and checks the shape of a list: no circle can be written in a list that passes.
    ///
    /// # Errors
    /// The text of the first problem: a parse error, a repeated repo or crate, a repo without a listed prefix, a lowest repo that is not alone on the lowest layer, a name in `only` that
    /// is no repo or no repo of a lower layer.
    pub fn parse(text: &str) -> Result<Self, String> {
        let d: Self = toml::from_str(text).map_err(|e| format!("repo-graph.toml: {e}"))?;
        d.shape()?;
        Ok(d)
    }

    fn shape(&self) -> Result<(), String> {
        if self.repo_prefixes.is_empty() {
            return Err("repo-graph.toml: repo_prefixes is empty (it would judge nothing)".into());
        }
        let mut names = BTreeSet::new();
        let mut crates = BTreeSet::new();
        for r in &self.repo {
            if !names.insert(r.name.as_str()) {
                return Err(format!("repo-graph.toml: repo {} is listed twice", r.name));
            }
            if !self.judges(&r.name) {
                return Err(format!(
                    "repo-graph.toml: repo {} has none of the listed prefixes",
                    r.name
                ));
            }
            for c in &r.crates {
                if !crates.insert(c.as_str()) {
                    return Err(format!("repo-graph.toml: crate {c} is owned twice"));
                }
            }
        }
        let low = self
            .get(&self.lowest)
            .ok_or_else(|| format!("repo-graph.toml: lowest repo {} is not listed", self.lowest))?;
        if self
            .repo
            .iter()
            .any(|r| r.name != low.name && r.layer <= low.layer)
        {
            return Err(
                "repo-graph.toml: a repo sits on or below the layer of the lowest repo".into(),
            );
        }
        for r in &self.repo {
            for u in r.only.iter().flatten() {
                let used = self.get(u).ok_or_else(|| {
                    format!("repo-graph.toml: {} names {u} in only: not a repo", r.name)
                })?;
                if used.layer >= r.layer {
                    return Err(format!(
                        "repo-graph.toml: {} names {u} in only, which is not on a lower layer",
                        r.name
                    ));
                }
            }
        }
        Ok(())
    }

    /// The repo of this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Repo> {
        self.repo.iter().find(|r| r.name == name)
    }

    /// Whether the rule judges a repo or crate of this name.
    #[must_use]
    pub fn judges(&self, name: &str) -> bool {
        self.repo_prefixes
            .iter()
            .any(|p| name.starts_with(p.as_str()))
    }

    /// The repo that owns a crate: a listed crate name first, else the longest repo name that is the crate name or its prefix before a `-`.
    #[must_use]
    pub fn owner(&self, krate: &str) -> Option<&Repo> {
        if let Some(r) = self
            .repo
            .iter()
            .find(|r| r.crates.iter().any(|c| c == krate))
        {
            return Some(r);
        }
        self.repo
            .iter()
            .filter(|r| {
                krate == r.name
                    || krate
                        .strip_prefix(r.name.as_str())
                        .is_some_and(|rest| rest.starts_with('-'))
            })
            .max_by_key(|r| r.name.len())
    }

    /// Whether `from` may use `to`: the same repo, the lowest repo, or (within `only` when set) a repo of a strictly lower layer.
    #[must_use]
    pub fn may_use(&self, from: &Repo, to: &Repo) -> bool {
        if from.name == to.name || to.name == self.lowest {
            return true;
        }
        if to.layer >= from.layer {
            return false;
        }
        from.only
            .as_ref()
            .is_none_or(|only| only.contains(&to.name))
    }

    /// Every allowed edge `(from, to)` of the list; a test walks them to show that no circle exists.
    #[must_use]
    pub fn edges(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for a in &self.repo {
            for b in &self.repo {
                if a.name != b.name && self.may_use(a, b) {
                    out.push((a.name.clone(), b.name.clone()));
                }
            }
        }
        out
    }
}
