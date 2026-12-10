//! Pattern: Composite walk (the features of one package form a graph; the object answers "what is switched on by these?" and "may these be passed without touching a skipped one?" itself - tell, don't ask).
//!
//! Built from `cargo metadata` (the features of the package AND the optional dependencies, so the implicit feature of an optional dependency that no `dep:` names is a feature
//! too), never from a read of `[features]`. Fail closed: the closure of what is passed (through `default`, other features, `dep:x`, `x/feat`; not through the weak `x?/feat`)
//! must not enable a skipped feature or the optional dependency behind it; it is never pruned silently.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, Context, Result};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Feature(String),
    Dep(String),
}

impl Node {
    fn show(&self) -> String {
        match self {
            Self::Feature(f) => format!("`{f}`"),
            Self::Dep(d) => format!("the optional dependency `{d}`"),
        }
    }
}

/// The features of one package at one version.
#[derive(Debug, Clone)]
pub struct FeatureGraph {
    features: BTreeMap<String, Vec<String>>,
}

/// What one entry of a feature list switches on.
fn enabled_by(entry: &str) -> Vec<Node> {
    if let Some(d) = entry.strip_prefix("dep:") {
        vec![Node::Dep(d.into())]
    } else if let Some((d, _)) = entry.split_once('/') {
        if d.ends_with('?') {
            Vec::new()
        } else {
            vec![Node::Dep(d.into()), Node::Feature(d.into())]
        }
    } else {
        vec![Node::Feature(entry.into())]
    }
}

impl FeatureGraph {
    /// The graph of `package` from the JSON of `cargo metadata --no-deps`.
    ///
    /// # Errors
    /// The package is not in the metadata.
    pub fn from_metadata(meta: &Value, package: &str) -> Result<Self> {
        let p = meta["packages"]
            .as_array()
            .and_then(|all| all.iter().find(|p| p["name"] == package))
            .with_context(|| format!("package {package} is not in the source workspace"))?;
        let mut features: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (k, v) in p["features"].as_object().into_iter().flatten() {
            let list = v.as_array().into_iter().flatten();
            features.insert(
                k.clone(),
                list.filter_map(|e| e.as_str().map(str::to_string))
                    .collect(),
            );
        }
        let named: BTreeSet<&str> = features
            .values()
            .flatten()
            .filter_map(|e| e.strip_prefix("dep:"))
            .collect();
        let implicit: Vec<String> = p["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["optional"] == true)
            .filter_map(|d| d["rename"].as_str().or_else(|| d["name"].as_str()))
            .filter(|n| !named.contains(n) && !features.contains_key(*n))
            .map(str::to_string)
            .collect();
        for n in implicit {
            features.insert(n.clone(), vec![format!("dep:{n}")]);
        }
        Ok(Self { features })
    }

    /// Does the package have this feature (written or implicit)?
    #[must_use]
    pub fn has(&self, feature: &str) -> bool {
        self.features.contains_key(feature)
    }

    /// The features to pass when `skipped` are left out: every feature including `default` and the implicit ones, minus the skipped.
    ///
    /// # Errors
    /// A skipped feature is `default`, or the closure of the rest enables a skipped feature or its optional dependency; the message names the feature that pulls it in.
    pub fn without(&self, skipped: &[&str]) -> Result<Vec<String>> {
        if skipped.contains(&"default") {
            bail!("`default` cannot be skipped: it is passed on purpose");
        }
        let passed: Vec<String> = self
            .features
            .keys()
            .filter(|k| !skipped.contains(&k.as_str()))
            .cloned()
            .collect();
        let reached = self.closure(&passed);
        for s in skipped {
            for banned in self.banned(s) {
                if let Some(by) = reached.get(&banned) {
                    bail!(
                        "the passed features enable skipped feature `{s}`: `{by}` enables {} (a skip must not be reachable from what is checked; fix the allow line or the features)",
                        banned.show()
                    );
                }
            }
        }
        Ok(passed)
    }

    /// The nodes that mean "the skipped feature is on": the feature itself and the optional dependencies it switches on.
    fn banned(&self, feature: &str) -> Vec<Node> {
        let mut out = vec![Node::Feature(feature.into()), Node::Dep(feature.into())];
        for e in self.features.get(feature).into_iter().flatten() {
            out.extend(
                enabled_by(e)
                    .into_iter()
                    .filter(|n| matches!(n, Node::Dep(_))),
            );
        }
        out
    }

    /// Everything switched on by `roots`, each with the feature that switched it on (a root is switched on by `(selected)`).
    fn closure(&self, roots: &[String]) -> BTreeMap<Node, String> {
        let mut reached: BTreeMap<Node, String> = BTreeMap::new();
        let mut todo: Vec<(Node, String)> = roots
            .iter()
            .map(|r| (Node::Feature(r.clone()), "(selected)".to_string()))
            .collect();
        while let Some((node, by)) = todo.pop() {
            if reached.contains_key(&node) {
                continue;
            }
            if let Node::Feature(f) = &node {
                for e in self.features.get(f).into_iter().flatten() {
                    todo.extend(enabled_by(e).into_iter().map(|n| (n, f.clone())));
                }
            }
            reached.insert(node, by);
        }
        reached
    }
}
