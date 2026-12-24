//! Pattern: Builder (plan builder, pure): folds the lines of the allow list into ONE plan per repo; the plan answers "which packages does tag X carry" (a Specification per package: `from <= tag`).
//!
//! Several lines may name the same repo (`owner/repo 0.4.0 a b` and `owner/repo 0.4.1 c`). The scan clones a repo+tag ONCE; the packages of that clone are
//! the union over all lines of the repo, each package with its OWN lower bound (the lowest `from` of the lines that name it). The result does not depend on the order of the lines.

use semver::Version;

use crate::allow::Source;

/// All lines of one repo, folded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoPlan {
    pub repo: String,
    /// Package, its lower bound and its optional last version (by lower bound, then the order inside the line). One name may stand twice with ranges that do not overlap.
    pub packages: Vec<(String, Version, Option<Version>)>,
    /// The `from` of every line (to report a line without a tag).
    pub froms: Vec<Version>,
}

impl RepoPlan {
    /// The packages a tag of this version carries (those whose lower bound is not above it).
    #[must_use]
    pub fn packages_at(&self, tag: &Version) -> Vec<String> {
        self.packages
            .iter()
            .filter(|(_, from, until)| from <= tag && until.as_ref().is_none_or(|u| tag <= u))
            .map(|(p, _, _)| p.clone())
            .collect()
    }

    /// The lowest lower bound: tags below it are not looked at.
    #[must_use]
    pub fn first(&self) -> Option<&Version> {
        self.froms.iter().min()
    }
}

/// Folds the lines into one plan per repo (repos in the order of their FIRST line in the file; `scan` moves a repo+tag only behind what it depends on).
#[must_use]
pub fn fold(sources: &[Source]) -> Vec<RepoPlan> {
    let mut repos: Vec<&str> = Vec::new();
    for s in sources {
        if !repos.contains(&s.repo.as_str()) {
            repos.push(&s.repo);
        }
    }
    repos
        .into_iter()
        .map(|repo| {
            let mut lines: Vec<&Source> = sources.iter().filter(|s| s.repo == repo).collect();
            lines.sort_by(|a, b| (&a.from, &a.packages).cmp(&(&b.from, &b.packages)));
            let mut packages: Vec<(String, Version, Option<Version>)> = Vec::new();
            for l in &lines {
                for p in &l.packages {
                    // the same name again only counts when its range does not overlap an earlier one (no `until` = no end: the old rule, the first line wins)
                    let overlaps = |(n, from, until): &(String, Version, Option<Version>)| {
                        n == p
                            && until.as_ref().is_none_or(|u| l.from <= *u)
                            && l.until.as_ref().is_none_or(|u| from <= u)
                    };
                    if !packages.iter().any(overlaps) {
                        packages.push((p.clone(), l.from.clone(), l.until.clone()));
                    }
                }
            }
            RepoPlan {
                repo: repo.to_string(),
                packages,
                froms: lines.iter().map(|l| l.from.clone()).collect(),
            }
        })
        .collect()
}
