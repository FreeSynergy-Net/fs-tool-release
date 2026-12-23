//! Pattern: Value Object - one checked checkout (repo + tag) of this run and the own-registry dependencies of its pending packages; `order_units` puts the run in dependency order.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use semver::{Version, VersionReq};

use super::order::{dependencies_first, dependencies_first_partial, Need};
use crate::allow::TagInfo;

/// A dependency of a pending package on a crate of an own (alternative) registry.
#[derive(Debug, Clone)]
pub(super) struct Dep {
    pub package: String,
    pub name: String,
    pub req: VersionReq,
    /// Index URL of the registry, as cargo reads it from the source repo.
    pub registry: String,
    /// A development dependency (the minimum check does not ask it, `dep_minimum`).
    pub dev: bool,
}

/// One tag that passed all checks before packaging.
#[derive(Debug, Clone)]
pub(super) struct Unit {
    pub repo: String,
    pub tag: TagInfo,
    pub commit: String,
    pub dir: PathBuf,
    /// Packages of the tag (packaged in ONE call).
    pub wanted: Vec<String>,
    /// Those of `wanted` that are not in the index yet, dependencies first after `order_units`.
    pub pending: Vec<String>,
    pub deps: Vec<Dep>,
    /// Registries in which this unit needs a crate of an EARLIER unit of the same run.
    pub from_run: Vec<String>,
    /// Set on the one-package parts of a unit that is packaged step by step (see `Unit::parts`).
    pub part: Option<String>,
}

/// The own-registry dependencies (all kinds: the index checks all of them) of `packages` in the checkout.
pub(super) fn deps_of(dir: &Path, packages: &[String]) -> Result<Vec<Dep>> {
    let doc = crate::manifest::metadata(dir)?;
    let mut out = Vec::new();
    for pkg in doc["packages"].as_array().into_iter().flatten() {
        let Some(package) = packages.iter().find(|p| pkg["name"] == p.as_str()) else {
            continue;
        };
        for d in pkg["dependencies"].as_array().into_iter().flatten() {
            let (Some(name), Some(registry)) = (d["name"].as_str(), d["registry"].as_str()) else {
                continue;
            };
            let req = d["req"]
                .as_str()
                .context("dependency without a requirement")?;
            out.push(Dep {
                package: package.clone(),
                name: name.to_string(),
                req: VersionReq::parse(req)?,
                registry: registry.to_string(),
                dev: d["kind"].as_str() == Some("dev"),
            });
        }
    }
    Ok(out)
}

impl Unit {
    /// A unit with several pending packages that needs the staged registry is packaged one package at a time: cargo's own overlay of the
    /// packages of one call does not work under source replacement, so a package would not see its sibling of the same tag (person 0.6.2:
    /// `fs-person-service` needs `fs-person ^0.6.2`). Each part is packaged after the sibling before it was entered into the staged registry.
    pub(super) fn parts(&self) -> Vec<Unit> {
        self.pending
            .iter()
            .map(|p| Unit {
                wanted: vec![p.clone()],
                pending: vec![p.clone()],
                part: Some(p.clone()),
                ..self.clone()
            })
            .collect()
    }

    fn offers(&self, d: &Dep) -> bool {
        self.pending.contains(&d.name) && d.req.matches(&self.tag.version)
    }

    /// The first own-registry dependency of a pending package that nobody can offer: not the unit itself, not a unit planned before it in this
    /// run (`offered`: package and version), not the index. `None` = every minimum is met and the unit may be packaged.
    ///
    /// # Errors
    /// The index file of a dependency is damaged.
    pub(super) fn unmet(
        &self,
        registry_dir: &Path,
        offered: &[(String, Version)],
    ) -> Result<Option<String>> {
        for d in self
            .deps
            .iter()
            .filter(|d| !d.dev && self.pending.contains(&d.package))
        {
            let brought = self.offers(d)
                || offered
                    .iter()
                    .any(|(name, version)| name == &d.name && d.req.matches(version));
            if !brought && !crate::dep_minimum::satisfied(registry_dir, &d.name, &d.req)? {
                return Ok(Some(format!("{} needs {} {}", d.package, d.name, d.req)));
            }
        }
        Ok(None)
    }

    /// The packages this unit puts into the index when it is planned, with their version.
    pub(super) fn brings(&self) -> impl Iterator<Item = (String, Version)> + '_ {
        self.pending
            .iter()
            .map(|p| (p.clone(), self.tag.version.clone()))
    }

    fn label(&self) -> String {
        format!("{} {}", self.repo, self.tag.name)
    }

    /// Orders the pending packages so that a package follows its siblings of the same tag.
    fn order_packages(&mut self) -> Result<()> {
        let needs: Vec<Vec<Need>> = self
            .pending
            .iter()
            .map(|p| {
                self.deps
                    .iter()
                    .filter(|d| &d.package == p && &d.name != p && self.offers(d))
                    .filter_map(|d| {
                        let on = self.pending.iter().position(|n| n == &d.name)?;
                        let why = format!("{p} requires {} {} of the same tag", d.name, d.req);
                        Some(Need { on, why })
                    })
                    .collect()
            })
            .collect();
        let order = dependencies_first(&self.pending, &needs)?;
        self.pending = order.into_iter().map(|i| self.pending[i].clone()).collect();
        Ok(())
    }
}

/// The unit that brings `d` into this run: the lowest matching version; none if the unit `at` brings it itself.
fn provider(units: &[Unit], at: usize, d: &Dep) -> Option<usize> {
    if units[at].offers(d) {
        return None;
    }
    let version = |i: &usize| -> &Version { &units[*i].tag.version };
    // a tag never needs a LATER tag of its own repo: a sibling requirement `^0.8.1` of v0.8.1 is the sibling of v0.8.1 (or an entered one), never of v0.8.2
    // (that made a false cycle: 0.8.1 "needs" 0.8.2, which waits for 0.8.1 by the oldest-first rule)
    let later_of_same_repo =
        |i: usize| units[i].repo == units[at].repo && units[i].tag.version > units[at].tag.version;
    (0..units.len())
        .filter(|&i| units[i].offers(d) && !later_of_same_repo(i))
        .min_by(|a, b| version(a).cmp(version(b)))
}

/// Puts the units (given in allow-list order, tags oldest first) into dependency order; the tags of one repo stay in their order.
/// A really bad group (a cycle) and every unit that needs it is quarantined: it is returned in `held` with the reason, never fatal for the rest.
///
/// # Errors
/// The packages of one unit form a cycle among themselves.
pub(super) fn order_units(mut units: Vec<Unit>) -> Result<Ordered> {
    let mut needs = Vec::with_capacity(units.len());
    for at in 0..units.len() {
        let mut n: Vec<Need> = (0..at)
            .rev()
            .find(|&i| units[i].repo == units[at].repo)
            .into_iter()
            .map(|on| Need {
                on,
                why: "the tags of one repo are entered oldest first".into(),
            })
            .collect();
        let mut from_run = Vec::new();
        for d in &units[at].deps {
            if let Some(i) = provider(&units, at, d) {
                n.push(Need {
                    on: i,
                    why: format!(
                        "{} requires {} {} (registry {}), which {} brings",
                        d.package,
                        d.name,
                        d.req,
                        d.registry,
                        units[i].label()
                    ),
                });
                from_run.push(d.registry.clone());
            }
        }
        from_run.sort();
        from_run.dedup();
        units[at].from_run = from_run;
        needs.push(n);
    }
    let names: Vec<String> = units.iter().map(Unit::label).collect();
    let partial = dependencies_first_partial(&names, &needs);
    let held = partial
        .held
        .iter()
        .map(|(i, why)| format!("{}: {why}", names[*i]))
        .collect();
    let mut slots: Vec<Option<Unit>> = units.into_iter().map(Some).collect();
    let mut sorted: Vec<Unit> = partial
        .order
        .into_iter()
        .filter_map(|i| slots[i].take())
        .collect();
    for u in &mut sorted {
        u.order_packages()?;
    }
    Ok(Ordered {
        units: sorted,
        held,
    })
}

/// The run in dependency order, and the units that were held back with the reason each.
pub(super) struct Ordered {
    pub units: Vec<Unit>,
    pub held: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(v: &str) -> TagInfo {
        TagInfo {
            krate: None,
            name: format!("v{v}"),
            version: Version::parse(v).unwrap(),
            tag_object: String::new(),
            commit: None,
        }
    }

    fn unit(repo: &str, v: &str, pending: &[&str], deps: &[(&str, &str, &str)]) -> Unit {
        Unit {
            repo: repo.into(),
            tag: tag(v),
            commit: String::new(),
            dir: PathBuf::new(),
            wanted: pending.iter().map(ToString::to_string).collect(),
            pending: pending.iter().map(ToString::to_string).collect(),
            deps: deps
                .iter()
                .map(|(p, n, r)| Dep {
                    package: (*p).into(),
                    name: (*n).into(),
                    req: VersionReq::parse(r).unwrap(),
                    registry: "freesynergy".into(),
                    dev: false,
                })
                .collect(),
            from_run: Vec::new(),
            part: None,
        }
    }

    /// The case of fs-kernel-interfaces v0.8.1 + v0.8.2 (C6): the sibling `b` of v0.8.1 is already entered, so 0.8.1 has only `a` pending
    /// and `a` requires `b ^0.8.1`; only the 0.8.2 unit offers a `b`. That is no cycle: a tag never needs a later tag of its own repo.
    #[test]
    fn two_unentered_tags_of_one_repo_are_no_false_cycle() {
        let units = vec![
            unit("r", "0.8.1", &["a"], &[("a", "b", "^0.8.1")]),
            unit("r", "0.8.2", &["a", "b"], &[("a", "b", "^0.8.1")]),
        ];
        let o = order_units(units).unwrap();
        assert!(o.held.is_empty(), "{:?}", o.held);
        let tags: Vec<_> = o.units.iter().map(|u| u.tag.name.clone()).collect();
        assert_eq!(tags, ["v0.8.1", "v0.8.2"]);
    }

    #[test]
    fn a_really_bad_group_is_held_and_an_unrelated_repo_is_still_ordered() {
        // x needs y and y needs x (two repos, a real cycle); z is unrelated
        let units = vec![
            unit("x", "1.0.0", &["xa"], &[("xa", "ya", "^1")]),
            unit("y", "1.0.0", &["ya"], &[("ya", "xa", "^1")]),
            unit("z", "1.0.0", &["za"], &[]),
        ];
        let o = order_units(units).unwrap();
        assert_eq!(o.units.len(), 1);
        assert_eq!(o.units[0].repo, "z");
        assert!(
            o.held.iter().any(|h| h.contains("dependency cycle")),
            "{:?}",
            o.held
        );
    }
}
