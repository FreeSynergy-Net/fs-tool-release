//! Pattern: Derived view (the attested path: releases in, index files out; the floors of 17.2 that need no bytes are code here).

use std::collections::{BTreeMap, BTreeSet};

use crate::import::version_order;
use crate::release::{Attestations, Lists, Releases};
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
}

/// The index of `world` for `previous` (the rows of the last deployed index: nothing in it may change).
///
/// STEP 2 fills dependencies and features from the `.crate` bytes; here the row carries identity and checksum only.
#[must_use]
pub fn generate(
    world: &dyn Releases,
    attest: &dyn Attestations,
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
    for rel in &releases {
        let slug = rel.repo.slug.clone();
        if rel.repo.fork || rel.repo.archived {
            report
                .red
                .insert(slug, "a fork or an archived repo gets no row".into());
            continue;
        }
        for asset in &rel.assets {
            if !valid_name(&asset.name) || !attest.verified(rel, asset) {
                report.red.insert(
                    slug.clone(),
                    format!(
                        "{} {}: not attested or not a valid name",
                        asset.name, asset.version
                    ),
                );
                continue;
            }
            if let Some(old) = previous.get(&(asset.name.clone(), asset.version.clone())) {
                if old.cksum != asset.sha256 {
                    report.red.insert(
                        slug.clone(),
                        format!(
                            "{} {}: a written row has another checksum",
                            asset.name, asset.version
                        ),
                    );
                    continue;
                }
            }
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
            let mut row = Row::new(&asset.name, &asset.version, &asset.sha256);
            row.yanked = Lists::has(&lists.yanks, &asset.name, &asset.version);
            if !Lists::has(&lists.skips, &asset.name, &asset.version) {
                rows.entry(asset.name.clone()).or_default().push(row);
            }
        }
    }
    for (name, mut list) in rows {
        list.sort_by(|a, b| version_order(&a.vers, &b.vers));
        report.files.insert(path_of(&name), file_text(&list));
    }
    report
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
            let moved = lists.transfers.iter().any(|(n, from, to, at)| {
                n == name
                    && from == current
                    && to == slug
                    && version_order(version, at) != std::cmp::Ordering::Less
            });
            if moved {
                owner.insert(name.to_string(), slug.to_string());
            }
            moved
        }
    }
}
