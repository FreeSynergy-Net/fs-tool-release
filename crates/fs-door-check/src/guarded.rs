//! Which features are for tests only, and which other features switch them on.
//!
//! Pattern: Value Object - the set of (package, feature) pairs that switch a listed feature on, grown from `configs/doors/features.toml` over the graph until it stops growing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cargo_metadata::{Dependency, DependencyKind, Package};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    package: String,
    feature: String,
    #[allow(dead_code)]
    reason: String,
    /// The versions of the package that were published WITH this feature, for a feature the head no longer has: a head of the owner
    /// repo that lacks it is then a note, not red (the name stays guarded for every consumer).
    #[serde(default)]
    indexed_versions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    feature: Vec<Entry>,
}

/// Pattern: Value Object - every (package, feature) that must not be switched on outside tests.
#[derive(Debug)]
pub(crate) struct Guarded(
    BTreeSet<(String, String)>,
    BTreeMap<(String, String), Vec<String>>,
);

impl Guarded {
    /// Reads the central list; an unreadable or empty list is an error, never "nothing guarded".
    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file: File = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if file.feature.is_empty() {
            return Err(format!("{}: no feature listed", path.display()));
        }
        let mut pairs = BTreeSet::new();
        let mut indexed = BTreeMap::new();
        for e in file.feature {
            let key = (e.package, e.feature);
            if !e.indexed_versions.is_empty() {
                indexed.insert(key.clone(), e.indexed_versions);
            }
            pairs.insert(key);
        }
        Ok(Self(pairs, indexed))
    }

    /// The listed pairs whose package is a MEMBER of this workspace but has no such feature: a stale name (the feature or the package was renamed) guards nothing, so it is red,
    /// never a vacuous green. Only the owner repo can say it: a registry copy in the graph may be an older version without the feature (no caller is red before it takes that version).
    /// Exception, by a field of the entry: the feature was REMOVED from the head, but the versions named in `indexed_versions` still carry it and a consumer can resolve them: the
    /// name stays guarded (consumers stay red) and the head gets a note, not a red (a head whose own version is one of those versions stays red).
    /// Returns `(red lines, notes)`.
    pub(crate) fn stale(&self, packages: &[&Package]) -> (Vec<String>, Vec<String>) {
        let (mut red, mut notes) = (Vec::new(), Vec::new());
        for (package, feature) in &self.0 {
            for p in packages.iter().filter(|p| &p.name == package) {
                if p.features.contains_key(feature) {
                    continue;
                }
                let key = (package.clone(), feature.clone());
                match self.1.get(&key).filter(|v| !v.contains(&p.version.to_string())) {
                    Some(versions) => notes.push(format!(
                        "doors NOTE: configs/doors/features.toml lists {package}/{feature}; this head has no feature {feature} any more, only the published versions {} carry it (the name stays guarded; drop the entry when no resolvable version has it)",
                        versions.join(", ")
                    )),
                    None => red.push(format!("configs/doors/features.toml lists {package}/{feature}, but the package {package} has no feature {feature} (stale name: it guards nothing)")),
                }
            }
        }
        (red, notes)
    }

    fn holds(&self, package: &str, feature: &str) -> bool {
        self.0.contains(&(package.to_owned(), feature.to_owned()))
    }

    /// The first of these requested features of `package` that is guarded (`default` counts when it is on).
    pub(crate) fn requested<'a>(
        &self,
        package: &str,
        features: impl IntoIterator<Item = &'a str>,
        default_on: bool,
    ) -> Option<&'a str> {
        features
            .into_iter()
            .chain(default_on.then_some("default"))
            .find(|f| self.holds(package, f))
    }

    /// The guarded feature this declaration switches on, if any.
    pub(crate) fn declared<'a>(&self, dependency: &'a Dependency) -> Option<&'a str> {
        self.requested(
            &dependency.name,
            dependency.features.iter().map(String::as_str),
            dependency.uses_default_features,
        )
    }

    /// Adds every feature that forwards a guarded one, over all packages, until nothing changes.
    pub(crate) fn grow(&mut self, packages: &[Package]) {
        loop {
            let mut found = Vec::new();
            for package in packages {
                for (feature, entries) in &package.features {
                    if !self.holds(&package.name, feature)
                        && entries.iter().any(|e| self.switches_on(package, e))
                    {
                        found.push((package.name.clone(), feature.clone()));
                    }
                }
            }
            if found.is_empty() {
                return;
            }
            self.0.extend(found);
        }
    }

    /// One entry of a feature list: `f`, `dep:d`, `d/f` or `d?/f` (`d` is the name in the manifest, so a renamed one too).
    fn switches_on(&self, package: &Package, entry: &str) -> bool {
        let (name, feature, activates) = if let Some(name) = entry.strip_prefix("dep:") {
            (name, None, true)
        } else if let Some((name, feature)) = entry.split_once('/') {
            match name.strip_suffix('?') {
                Some(weak) => (weak, Some(feature), false),
                None => (name, Some(feature), true),
            }
        } else {
            return self.holds(&package.name, entry);
        };
        package
            .dependencies
            .iter()
            .filter(|d| d.kind != DependencyKind::Development)
            .filter(|d| d.rename.as_deref().unwrap_or(&d.name) == name)
            .any(|d| {
                feature.is_some_and(|f| self.holds(&d.name, f))
                    || (activates && self.declared(d).is_some())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list with the entry `fs-os-linux/fake` and the field `indexed_versions` (the name stays guarded for a consumer of an indexed version).
    #[test]
    fn a_name_with_indexed_versions_stays_guarded_for_every_consumer() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("features.toml");
        std::fs::write(
            &path,
            "[[feature]]\npackage = \"fs-os-linux\"\nfeature = \"fake\"\nreason = \"x\"\nindexed_versions = [\"0.0.1\", \"0.1.0\"]\n",
        )
        .expect("write");
        let guarded = Guarded::read(&path).expect("reads");
        assert_eq!(
            guarded.requested("fs-os-linux", ["fake"], false),
            Some("fake")
        );
        assert_eq!(guarded.requested("fs-os-linux", ["other"], false), None);
        // the field never unlists the pair
        assert!(guarded.holds("fs-os-linux", "fake"));
    }
}
