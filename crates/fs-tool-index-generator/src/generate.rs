//! Pattern: Derived view (the attested path: releases in, index files out; every floor of 17.2 that the library can check is code here).

use std::collections::{BTreeMap, BTreeSet};

use crate::class::Class;
use crate::import::{version_order, CrateFiles};
use crate::manifest::{row_from_crate, same_registry, CRATES_IO};
use crate::release::{Asset, Attestations, Lists, Release, Releases, SecurityNames, Transfer};
use crate::row::{file_text, path_of, valid_name, Row};

/// The result of one run.
#[derive(Debug, Default)]
pub struct Report {
    /// Index files by path (`config.json` excluded), byte-stable.
    pub files: BTreeMap<String, String>,
    /// Repos that are RED in this run, with the reason (one bad release never blocks the others).
    pub red: BTreeMap<String, String>,
    /// First appearances of a name (named in the daily report).
    pub first_seen: Vec<String>,
    /// The rows behind `files`, by crate name, in file order (so two sources can be joined into one file per crate: see `combine`).
    pub rows: BTreeMap<String, Vec<Row>>,
    /// The class of every row by `(name, version)`: attested (with its provenance) or imported. Never inferred.
    pub classes: BTreeMap<(String, String), Class>,
}

/// The index of `world` for `previous` (the rows of the last deployed index: nothing in it may change). A row exists only when the attestation
/// holds, the `.crate` bytes hash to the attested digest, the crate says the name and version of the asset, and no dependency names a registry
/// that is not ours, not crates.io and not allowed. The row carries everything the crate's own manifest says (also `rust_version`).
#[must_use]
pub fn generate(
    world: &dyn Releases,
    attest: &dyn Attestations,
    files: &dyn CrateFiles,
    security: &dyn SecurityNames,
    lists: &Lists,
    previous: &BTreeMap<(String, String), Row>,
) -> Report {
    let mut report = Report::default();
    let mut releases = world.all();
    releases.sort_by(|a, b| {
        (a.attested_at, a.repo.id, &a.tag).cmp(&(b.attested_at, b.repo.id, &b.tag))
    });
    let mut owner: BTreeMap<String, String> = BTreeMap::new();
    let mut rows: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut classes: BTreeMap<(String, String), Class> = BTreeMap::new();
    for rel in &releases {
        let slug = rel.repo.slug.clone();
        if rel.repo.fork || rel.repo.archived {
            report
                .red
                .insert(slug, "a fork or an archived repo gets no row".into());
            continue;
        }
        if rel
            .assets
            .windows(2)
            .any(|pair| pair[0].run_uri != pair[1].run_uri)
        {
            report.red.insert(
                slug,
                format!(
                    "{}: the assets of one release come from different workflow runs",
                    rel.tag
                ),
            );
            continue;
        }
        for asset in &rel.assets {
            let (row, signer_commit) =
                match one(rel, asset, attest, files, security, lists, previous) {
                    Ok(done) => done,
                    Err(why) => {
                        report.red.insert(
                            slug.clone(),
                            format!("{} {}: {why}", asset.name, asset.version),
                        );
                        continue;
                    }
                };
            if !claim(&mut owner, lists, &slug, &asset.name, &asset.version) {
                report.red.insert(
                    slug.clone(),
                    format!("{}: the name belongs to another repo", asset.name),
                );
                continue;
            }
            if seen.insert(asset.name.clone()) {
                report.first_seen.push(asset.name.clone());
            }
            if !crate::release::Lists::has(&lists.skips, &asset.name, &asset.version) {
                classes.insert(
                    (asset.name.clone(), asset.version.clone()),
                    Class::Attested {
                        repository: slug.clone(),
                        tag: rel.tag.clone(),
                        signer_commit,
                    },
                );
                rows.entry(asset.name.clone()).or_default().push(row);
            }
        }
    }
    for (name, mut list) in rows {
        list.sort_by(|a, b| version_order(&a.vers, &b.vers));
        report.files.insert(path_of(&name), file_text(&list));
        report.rows.insert(name, list);
    }
    report.classes = classes;
    report
}

/// The row of one asset, or the floor that refused it.
fn one(
    rel: &Release,
    asset: &Asset,
    attest: &dyn Attestations,
    files: &dyn CrateFiles,
    security: &dyn SecurityNames,
    lists: &Lists,
    previous: &BTreeMap<(String, String), Row>,
) -> Result<(Row, String), String> {
    if !valid_name(&asset.name) {
        return Err("not a valid crate name".into());
    }
    if security.lists(&asset.name, &rel.repo.slug) {
        match lists.pinned.iter().find(|p| p.name == asset.name) {
            None => return Err(
                "a security name gets no row until data/crate-owners-pinned.toml names its repo"
                    .into(),
            ),
            Some(p) if p.repo != rel.repo.slug => {
                return Err(format!("a security name is pinned to {}", p.repo))
            }
            Some(_) => {}
        }
    }
    let signer_commit = attest.verified(rel, asset)?;
    let bytes = files
        .bytes(&asset.name, &asset.version)
        .ok_or("the .crate file is missing")?;
    let mut row = row_from_crate(&bytes, &lists.own_registries)?;
    if row.cksum != asset.sha256 {
        return Err(format!(
            "the recomputed sha256 {} is not the attested {}",
            row.cksum, asset.sha256
        ));
    }
    if row.name != asset.name || row.vers != asset.version {
        return Err(format!("the crate says {} {}", row.name, row.vers));
    }
    if let Some(old) = previous.get(&(asset.name.clone(), asset.version.clone())) {
        if old.cksum != row.cksum {
            return Err("a written row has another checksum".into());
        }
    }
    for dep in &row.deps {
        if let Some(reg) = &dep.registry {
            let allowed = same_registry(reg, CRATES_IO)
                || lists
                    .allowed_registries
                    .iter()
                    .any(|a| same_registry(a, reg));
            if !allowed {
                return Err(format!(
                    "dependency {} names the registry {reg}, which is not allowed",
                    dep.name
                ));
            }
        }
    }
    row.yanked = Lists::has(&lists.yanks, &asset.name, &asset.version);
    Ok((row, signer_commit))
}

/// First come, first owned; a transfer line moves the name from the listed version on.
fn claim(
    owner: &mut BTreeMap<String, String>,
    lists: &Lists,
    slug: &str,
    name: &str,
    version: &str,
) -> bool {
    match owner.get(name) {
        None => {
            owner.insert(name.to_string(), slug.to_string());
            true
        }
        Some(current) if current == slug => true,
        Some(current) => {
            let moved = lists.transfers.iter().any(|t: &Transfer| {
                t.name == name
                    && t.from == *current
                    && t.to == slug
                    && version_order(version, &t.from_version) != std::cmp::Ordering::Less
            });
            if moved {
                owner.insert(name.to_string(), slug.to_string());
            }
            moved
        }
    }
}
