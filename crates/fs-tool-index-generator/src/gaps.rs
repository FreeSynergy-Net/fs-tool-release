//! Pattern: Derived check (a pure function over the releases and the finished report): no version may be missing BELOW a version that is in the index.
//!
//! A crate's versions must arrive in order. When release `0.2.0` shipped the crate but got no row (an attestation failed, a floor refused it) and `0.3.0`
//! of the same crate has one, a consumer that resolves `0.3.0` would depend on a version the index never listed: the run is red instead.

use std::collections::{BTreeMap, BTreeSet};

use semver::Version;

use crate::{Lists, Release, Report};

/// The versions that a release shipped but the report has no row for, although a HIGHER version of the same crate has one. A version in the
/// skip list is a human decision and is not a gap. The key is `(crate name, version)`, the value says which row it sits below.
#[must_use]
pub fn version_gaps(
    releases: &[Release],
    lists: &Lists,
    report: &Report,
) -> BTreeMap<(String, String), String> {
    let mut shipped: BTreeSet<(String, String)> = BTreeSet::new();
    for release in releases {
        for asset in &release.assets {
            shipped.insert((asset.name.clone(), asset.version.clone()));
        }
    }
    let mut gaps = BTreeMap::new();
    for (name, version) in shipped {
        let rows = report.rows.get(&name).map_or(&[][..], Vec::as_slice);
        if rows.iter().any(|row| row.vers == version) || Lists::has(&lists.skips, &name, &version) {
            continue;
        }
        let Ok(parsed) = Version::parse(&version) else {
            // a shipped version that is no semver version cannot be ordered: it is a gap of its own, never skipped silently
            gaps.insert(
                (name.clone(), version.clone()),
                "shipped, no row, and the version is not a semver version".to_owned(),
            );
            continue;
        };
        let above = rows
            .iter()
            .filter_map(|row| Version::parse(&row.vers).ok())
            .filter(|row| *row > parsed)
            .min();
        if let Some(above) = above {
            gaps.insert(
                (name.clone(), version.clone()),
                format!("no row, but {above} of the same crate has one"),
            );
        }
    }
    gaps
}
