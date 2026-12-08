//! Pattern: Collecting Parameter, read side (the to-do list per crate and per check, and the first taking of the stock).

use std::collections::BTreeMap;
use std::fmt;

use crate::finding::Finding;
use crate::names::{CheckId, CrateName, Fix, Reason, RuleText};
use crate::stock::{self, Taken};
use crate::subject::Repo;

/// What one check left behind. Closed set, read in this file only.
#[derive(Clone, Debug)]
pub(crate) enum Outcome {
    Looked(Taken),
    Skipped(Reason),
}

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) check: CheckId,
    pub(crate) rule: RuleText,
    pub(crate) fix: Fix,
    pub(crate) outcome: Outcome,
}

impl Entry {
    /// Everything found, old and new.
    fn found(&self) -> Vec<&Finding> {
        match &self.outcome {
            Outcome::Looked(Taken::Sorted(s)) => s.new.0.iter().chain(&s.old.0).collect(),
            Outcome::Looked(Taken::NotTaken(f)) => f.0.iter().collect(),
            Outcome::Skipped(_) => Vec::new(),
        }
    }
}

/// The report of one repo.
#[derive(Clone, Debug, Default)]
pub struct Report(pub(crate) Vec<Entry>);

impl Report {
    /// Number of findings per check.
    #[must_use]
    pub fn counts(&self) -> Vec<(CheckId, usize)> {
        self.0.iter().map(|e| (e.check, e.found().len())).collect()
    }

    /// The stock this run would take: one entry per check that looked (empty places = clean).
    #[must_use]
    pub fn stock_entries(&self, repo: &Repo) -> Vec<stock::Entry> {
        self.0
            .iter()
            .filter(|e| matches!(e.outcome, Outcome::Looked(_)))
            .map(|e| {
                let mut places: Vec<_> = e.found().iter().map(|f| f.place.clone()).collect();
                places.sort();
                places.dedup();
                stock::Entry {
                    repo: repo.name().clone(),
                    id: repo.id(),
                    check: e.check,
                    places,
                }
            })
            .collect()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut crates: BTreeMap<&CrateName, Vec<(&Entry, Vec<&Finding>)>> = BTreeMap::new();
        for entry in &self.0 {
            let state = match &entry.outcome {
                Outcome::Skipped(why) => format!("skipped: {}", why.0),
                Outcome::Looked(Taken::NotTaken(_)) => "stock not taken".to_owned(),
                Outcome::Looked(Taken::Sorted(s)) => {
                    format!("{} new, {} gone", s.new.0.len(), s.gone.len())
                }
            };
            writeln!(
                f,
                "- {}: {} findings ({state})",
                entry.check.text(),
                entry.found().len()
            )?;
            let mut by_crate: BTreeMap<&CrateName, Vec<&Finding>> = BTreeMap::new();
            for finding in entry.found() {
                by_crate
                    .entry(&finding.place.krate)
                    .or_default()
                    .push(finding);
            }
            for (krate, mut found) in by_crate {
                found.sort_by(|a, b| a.place.cmp(&b.place));
                crates.entry(krate).or_default().push((entry, found));
            }
        }
        for (krate, checks) in crates {
            writeln!(f, "\n### {}", krate.0)?;
            for (entry, found) in checks {
                writeln!(f, "\n{} - {}", entry.check.text(), entry.rule.0)?;
                for finding in found {
                    writeln!(f, "- [ ] {finding}")?;
                }
                writeln!(f, "Fix: {}", entry.fix.0)?;
            }
        }
        Ok(())
    }
}
