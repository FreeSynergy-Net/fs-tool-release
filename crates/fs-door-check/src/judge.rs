//! Which uses are let through, and what is said about it. Pure: evidence and exceptions in, report out.
//!
//! Pattern: pure function - evidence and exceptions in, report out.

use std::collections::BTreeMap;

use crate::clippy::{Evidence, Use};
use crate::exceptions::{Counted, Exceptions};
use crate::list::CentralList;

/// Pattern: Value Object - the lines of one run and whether it is red.
#[derive(Debug, Default)]
pub struct Report {
    /// What to print, in order.
    pub lines: Vec<String>,
    /// Number of findings that make the gate red.
    pub red: usize,
}

impl Report {
    /// Puts the lines of an earlier check in front of this one.
    pub(crate) fn after(mut self, mut first: Self) -> Self {
        first.red += self.red;
        first.lines.append(&mut self.lines);
        first
    }

    pub(crate) fn nothing_to_check(list: &CentralList) -> Self {
        let names: Vec<_> = list.crates().into_iter().collect();
        Self {
            lines: vec![format!(
                "doors: nothing to check, none of {} is in the dependency graph",
                names.join(", ")
            )],
            red: 0,
        }
    }

    pub(crate) fn fail(&mut self, line: &str) {
        self.red += 1;
        self.lines.push(format!("doors RED: {line}"));
    }
}

/// Judges the evidence of one repo.
#[must_use]
pub fn judge(evidence: &Evidence, exceptions: &Exceptions, repo: &str) -> Report {
    let mut report = Report::default();
    for package in &evidence.silent {
        report.fail(&format!("package {package} did not report the canary: the central list did not reach it, nothing is proven"));
    }
    for path in &evidence.unresolved {
        let krate = path
            .split("::")
            .next()
            .unwrap_or_default()
            .replace('_', "-");
        let version = evidence.versions.get(&krate);
        match exceptions
            .not_yet
            .iter()
            .find(|p| &p.path == path && version.is_some_and(|v| v < &p.below))
        {
            Some(p) => report.lines.push(format!(
                "doors NOT YET: {path} is not in this code (below {}: {})",
                p.below, p.until
            )),
            None => report.fail(&format!(
                "{path} does not resolve: renamed or mistyped, the door is unguarded"
            )),
        }
    }
    let mut by_place: BTreeMap<(&str, &str), Vec<&Use>> = BTreeMap::new();
    for found in &evidence.uses {
        let held = exceptions
            .holder
            .iter()
            .any(|h| h.repo == repo && h.package == found.package && h.paths.contains(&found.path));
        if !held {
            by_place
                .entry((&found.file, &found.path))
                .or_default()
                .push(found);
        }
    }
    let mut counted: Vec<&Counted> = exceptions
        .allow
        .iter()
        .chain(&exceptions.open)
        .filter(|c| c.repo == repo)
        .collect();
    for ((file, path), uses) in by_place {
        let matching: Vec<_> = counted
            .iter()
            .filter(|c| c.file == file && c.path == path)
            .copied()
            .collect();
        let allowed: usize = matching.iter().map(|c| c.count).sum();
        if uses.len() > allowed {
            for u in &uses {
                report.fail(&format!(
                    "{file}:{}:{} uses {path} ({} found, {allowed} listed)",
                    u.line,
                    u.column,
                    uses.len()
                ));
            }
        } else if uses.len() < allowed {
            report.lines.push(format!("doors STALE: {file} {path}: {} found, {allowed} listed - lower the entry in configs/doors/allow.toml", uses.len()));
        }
        for c in &matching {
            if !c.removed_by.is_empty() {
                report.lines.push(format!(
                    "doors OPEN (known, removed by {}): {file} {path} x{}: {}",
                    c.removed_by,
                    uses.len(),
                    c.reason
                ));
            }
        }
        counted.retain(|c| !(c.file == file && c.path == path));
    }
    // an entry without any use is said, never red: the sites go away when the work lands, before the list is lowered
    for c in counted {
        report.lines.push(format!(
            "doors STALE: {} {}: nothing found, {} listed",
            c.file, c.path, c.count
        ));
    }
    let checked = evidence.uses.len();
    let red = report.red;
    report.lines.push(format!(
        "doors: repo {repo}, {checked} guarded uses seen, {red} red"
    ));
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(line: usize, package: &str, path: &str) -> Use {
        Use {
            file: "src/a.rs".into(),
            line,
            column: 1,
            path: path.into(),
            package: package.into(),
        }
    }

    fn list(text: &str) -> Exceptions {
        toml::from_str(text).expect("test list")
    }

    const ONE: &str = "[[allow]]\nrepo='r'\nfile='src/a.rs'\npath='p::x'\ncount=1\nreason='door'\n";

    #[test]
    fn counted_lets_exactly_the_count_through() {
        let mut evidence = Evidence::default();
        evidence.uses.insert(seen(1, "a", "p::x"));
        assert_eq!(judge(&evidence, &list(ONE), "r").red, 0);
        assert_eq!(judge(&evidence, &list(ONE), "other").red, 1);
        evidence.uses.insert(seen(2, "a", "p::x"));
        assert_eq!(judge(&evidence, &list(ONE), "r").red, 2);
    }

    #[test]
    fn a_holder_is_only_its_package_and_paths() {
        let holder =
            list("[[holder]]\nrepo='r'\npackage='a'\npaths=['p::x']\nreason='connection'\n");
        let mut evidence = Evidence::default();
        evidence.uses.insert(seen(1, "a", "p::x"));
        assert_eq!(judge(&evidence, &holder, "r").red, 0);
        evidence.uses.insert(seen(2, "b", "p::x"));
        evidence.uses.insert(seen(3, "a", "p::y"));
        assert_eq!(judge(&evidence, &holder, "r").red, 2);
    }

    #[test]
    fn unresolved_and_silent_are_red_unless_the_version_is_older() {
        let older = list("[[not-yet]]\npath='p::x'\nbelow='1.0.0'\nuntil='PR'\n");
        let mut evidence = Evidence::default();
        evidence.unresolved.insert("p::x".into());
        evidence
            .versions
            .insert("p".into(), "0.9.0".parse().expect("version"));
        assert_eq!(judge(&evidence, &Exceptions::default(), "r").red, 1);
        assert_eq!(judge(&evidence, &older, "r").red, 0);
        evidence.silent.insert("a".into());
        assert_eq!(judge(&evidence, &older, "r").red, 1);
        evidence.silent.clear();
        evidence
            .versions
            .insert("p".into(), "1.0.0".parse().expect("version"));
        assert_eq!(judge(&evidence, &older, "r").red, 1);
    }
}
