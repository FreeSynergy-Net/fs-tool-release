//! Pattern: none (the allow list of the registry repo and the tags of a source repo). Three line kinds (a small closed set): source lines, `semver-skip` lines ([`crate::skip`]) and `semver-skip-package` lines ([`crate::skip_package`]).

use std::process::Command;

use anyhow::{ensure, Context, Result};
use semver::Version;

use crate::skip::SemverSkip;
use crate::skip_package::PackageSkip;
use crate::tag::form_of_ref;

/// One line of the allow list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub repo: String,
    pub from: Version,
    /// The last version the line covers (`until=X.Y.Z` after the first version); `None` = no end. A package that leaves a repo ends its line here and
    /// a later line names the packages of the later tags (the scan of an old tag must not look for a package that tag never had).
    pub until: Option<Version>,
    pub packages: Vec<String>,
}

impl Source {
    /// Whether a tag of this version is inside the range of the line: not below the first version, not above `until`.
    #[must_use]
    pub fn covers(&self, version: &Version) -> bool {
        self.from <= *version && self.until.as_ref().is_none_or(|u| version <= u)
    }
}

/// One tag of a source repo as `git ls-remote --tags` shows it.
#[derive(Debug, Clone)]
pub struct TagInfo {
    pub name: String,
    /// The crate of a per-crate tag `<crate>-vX.Y.Z`; `None` = the lockstep tag `vX.Y.Z` (every crate of the repo).
    pub krate: Option<String>,
    pub version: Version,
    pub tag_object: String,
    /// The commit the tag points to (`^{}` line); `None` = a lightweight tag.
    pub commit: Option<String>,
}

/// The whole allow file: the source lines, the `semver-skip` lines and the `semver-skip-package` lines.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Allow {
    pub sources: Vec<Source>,
    pub skips: Vec<SemverSkip>,
    pub package_skips: Vec<PackageSkip>,
}

/// A name of an owner, repo, package, feature, workflow or job: no spaces, no slash.
#[must_use]
pub fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// Parses the allow list and returns its source lines (the `semver-skip` lines are checked too, but only the index gate uses them: see [`parse_allow_file`]).
///
/// # Errors
/// As [`parse_allow_file`].
pub fn parse_allow(text: &str) -> Result<Vec<Source>> {
    Ok(parse_allow_file(text)?.sources)
}

/// Parses the allow file: source lines and `semver-skip` lines. ONE malformed line, a duplicate package+feature, or a skip for a package no source line names = the whole file is refused.
///
/// # Errors
/// A line has no repo, no first version or no package, a name has unexpected characters, or a skip line is malformed, duplicate or names an unknown package.
pub fn parse_allow_file(text: &str) -> Result<Allow> {
    let mut out = Vec::new();
    let mut skips: Vec<SemverSkip> = Vec::new();
    let mut package_skips: Vec<PackageSkip> = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        if words[0] == SemverSkip::KEYWORD {
            let skip = SemverSkip::parse(&words).with_context(|| format!("line {}", n + 1))?;
            ensure!(
                !skips
                    .iter()
                    .any(|s| s.package == skip.package && s.feature == skip.feature),
                "line {}: duplicate semver-skip {} {}",
                n + 1,
                skip.package,
                skip.feature
            );
            skips.push(skip);
            continue;
        }
        if words[0] == PackageSkip::KEYWORD {
            let skip = PackageSkip::parse(&words).with_context(|| format!("line {}", n + 1))?;
            ensure!(
                !package_skips.iter().any(|s| s.package == skip.package),
                "line {}: duplicate semver-skip-package {}",
                n + 1,
                skip.package
            );
            package_skips.push(skip);
            continue;
        }
        let mut it = words.into_iter();
        let repo = it.next().unwrap_or_default();
        let from = it
            .next()
            .with_context(|| format!("line {}: first version missing", n + 1))?;
        let mut rest: Vec<&str> = it.collect();
        let until = match rest.first().and_then(|w| w.strip_prefix("until=")) {
            Some(v) => {
                let v =
                    Version::parse(v).with_context(|| format!("line {}: until `{v}`", n + 1))?;
                rest.remove(0);
                Some(v)
            }
            None => None,
        };
        let packages: Vec<String> = rest.into_iter().map(str::to_string).collect();
        let repo_ok = repo
            .split_once('/')
            .is_some_and(|(o, r)| name_ok(o) && name_ok(r) && !r.contains('/'));
        ensure!(repo_ok, "line {}: `{repo}` is not owner/repo", n + 1);
        ensure!(!packages.is_empty(), "line {}: no package", n + 1);
        check_package_names(&packages, n + 1)?;
        let from = Version::parse(from).with_context(|| format!("line {}: `{from}`", n + 1))?;
        ensure!(
            until.as_ref().is_none_or(|u| *u >= from),
            "line {}: until is below the first version",
            n + 1
        );
        out.push(Source {
            repo: repo.to_string(),
            from,
            until,
            packages,
        });
    }
    refuse_one_package_of_two_repos(&out)?;
    for s in &skips {
        ensure!(
            out.iter().any(|l| l.packages.contains(&s.package)),
            "semver-skip {} {}: the package is on no source line (stale line)",
            s.package,
            s.feature
        );
    }
    for s in &package_skips {
        ensure!(
            out.iter().any(|l| l.packages.contains(&s.package)),
            "semver-skip-package {}: the package is on no source line (stale line)",
            s.package
        );
        ensure!(
            !skips.iter().any(|f| f.package == s.package),
            "semver-skip-package {}: the package also has a semver-skip (feature) line; a pointer has no feature",
            s.package
        );
    }
    Ok(Allow {
        sources: out,
        skips,
        package_skips,
    })
}

/// The package names of source line `line`: only name characters, and lower case (the index stores a crate under its lower-case name).
fn check_package_names(packages: &[String], line: usize) -> Result<()> {
    ensure!(
        packages.iter().all(|p| name_ok(p)),
        "line {line}: bad package name"
    );
    ensure!(
        packages
            .iter()
            .all(|p| !p.bytes().any(|b| b.is_ascii_uppercase())),
        "line {line}: a package name is lower case (the index stores a crate under its lower-case name)"
    );
    Ok(())
}

/// The name under which the index stores a crate: ASCII lower case, `_` read as `-` (so `fs-objects`, `fs_objects` and `FS-Objects` are one crate).
fn index_name(package: &str) -> String {
    package.to_ascii_lowercase().replace('_', "-")
}

/// A package belongs to ONE repo at a time: two lines of different repos that name the same package and whose version ranges overlap (an open line has no
/// `until=`) are refused, so a package that moves to another repo ends the old line with `until=` first.
fn refuse_one_package_of_two_repos(lines: &[Source]) -> Result<()> {
    for (i, a) in lines.iter().enumerate() {
        for b in &lines[i + 1..] {
            if a.repo == b.repo {
                continue;
            }
            let overlap = b.until.as_ref().is_none_or(|u| a.from <= *u)
                && a.until.as_ref().is_none_or(|u| b.from <= *u);
            if !overlap {
                continue;
            }
            if let Some(p) = a
                .packages
                .iter()
                .find(|p| b.packages.iter().any(|q| index_name(p) == index_name(q)))
            {
                anyhow::bail!(
                    "package `{p}` is named by `{}` (from {}) and by `{}` (from {}) with overlapping versions: end the old line with `until=X.Y.Z`",
                    a.repo,
                    a.from,
                    b.repo,
                    b.from
                );
            }
        }
    }
    Ok(())
}

/// The git address of `repo` below `base`.
#[must_use]
pub fn url_of(base: &str, repo: &str) -> String {
    format!("{}/{repo}.git", base.trim_end_matches('/'))
}

/// All release tags `vX.Y.Z` of a repo, oldest first (other tags are ignored).
///
/// # Errors
/// `git ls-remote` fails.
pub fn list_tags(url: &str) -> Result<Vec<TagInfo>> {
    let out = Command::new("git")
        .args(["ls-remote", "--tags", url])
        .output()
        .context("cannot start git")?;
    ensure!(
        out.status.success(),
        "git ls-remote {url} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let mut tags: Vec<TagInfo> = Vec::new();
    for line in text.lines() {
        let Some((sha, r)) = line.split_once('\t') else {
            continue;
        };
        let (r, peeled) = r.strip_suffix("^{}").map_or((r, false), |x| (x, true));
        let Ok(form) = form_of_ref(r) else { continue };
        let Ok(version) = Version::parse(&form.version) else {
            continue;
        };
        let name = r.trim_start_matches("refs/tags/").to_string();
        if peeled {
            if let Some(t) = tags.iter_mut().find(|t| t.name == name) {
                t.commit = Some(sha.to_string());
            }
        } else {
            tags.push(TagInfo {
                name,
                krate: form.krate,
                version,
                tag_object: sha.to_string(),
                commit: None,
            });
        }
    }
    tags.sort_by(|a, b| a.version.cmp(&b.version));
    Ok(tags)
}
