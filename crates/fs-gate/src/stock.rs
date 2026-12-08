//! Pattern: Specification + Memento (the old stock: the breaks that existed before a check, by place; an entry may only lose places).
//!
//! An entry for (repo, check) means: the stock of that pair is taken and closed (`places = []` = clean). No entry: not taken.
//! A renamed or moved item is a new finding: pairs "A became B" would let one break be traded for another.

use serde::{Deserialize, Serialize};

use crate::finding::{Findings, Place};
use crate::names::{CheckId, CrateName, ItemPath, Reason, RepoId, RepoName};
use crate::profile::known;
use crate::ratchet::{Loosening, Ratchet};

/// The stock shipped with this revision (never taken from the repo under inspection).
pub const EMBEDDED: &str = include_str!("../../../data/gate-stock.toml");

/// The old breaks of one check in one repo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub repo: RepoName,
    pub id: RepoId,
    pub check: CheckId,
    pub places: Vec<Place>,
}

/// The findings of one check against a taken stock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sorted {
    /// Not listed: the profile judges these.
    pub new: Findings,
    /// Listed: the to-do list.
    pub old: Findings,
    /// Listed but no longer found: to be struck from the list.
    pub gone: Vec<Place>,
}

/// Closed set; read in one place ([`crate::audit`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    Sorted(Sorted),
    NotTaken(Findings),
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    #[serde(default)]
    entry: Vec<Row>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    repo: String,
    repository_id: u64,
    check: String,
    places: Vec<PlaceRow>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceRow {
    #[serde(rename = "crate")]
    krate: String,
    item: String,
}

/// The whole list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stock {
    entries: Vec<Entry>,
}

impl Stock {
    /// A stock of these entries.
    #[must_use]
    pub fn of(entries: Vec<Entry>) -> Self {
        Self { entries }
    }

    /// Parses the data.
    ///
    /// # Errors
    /// Not valid TOML of the shape, an unknown check id, or one (repo, check) twice.
    pub fn parse(text: &str, ids: &[CheckId]) -> Result<Self, Reason> {
        let data: Data = toml::from_str(text).map_err(|e| Reason(format!("stock: {e}")))?;
        let mut stock = Self::default();
        for row in data.entry {
            let check = known(ids, &row.check)?;
            if stock.entry(RepoId(row.repository_id), check).is_some() {
                return Err(Reason(format!("stock: {} {} twice", row.repo, row.check)));
            }
            stock.entries.push(Entry {
                repo: RepoName(row.repo),
                id: RepoId(row.repository_id),
                check,
                places: row
                    .places
                    .into_iter()
                    .map(|p| Place {
                        krate: CrateName(p.krate),
                        item: ItemPath(p.item),
                    })
                    .collect(),
            });
        }
        Ok(stock)
    }

    /// The data form (for the first taking: written by the gate, never typed by hand).
    ///
    /// # Errors
    /// Cannot be written as TOML.
    pub fn text(&self) -> Result<String, Reason> {
        let data = Data {
            entry: self
                .entries
                .iter()
                .map(|e| Row {
                    repo: e.repo.0.clone(),
                    repository_id: e.id.0,
                    check: e.check.text().to_owned(),
                    places: e
                        .places
                        .iter()
                        .map(|p| PlaceRow {
                            krate: p.krate.0.clone(),
                            item: p.item.0.clone(),
                        })
                        .collect(),
                })
                .collect(),
        };
        toml::to_string(&data).map_err(|e| Reason(format!("stock: {e}")))
    }

    /// The entry of this pair (repository id 0 means "no repository" and never matches).
    #[must_use]
    pub fn entry(&self, repo: RepoId, check: CheckId) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| repo.0 != 0 && e.id == repo && e.check == check)
    }

    /// Splits findings into new, old and gone.
    #[must_use]
    pub fn sort(&self, repo: RepoId, check: CheckId, found: Findings) -> Taken {
        let Some(entry) = self.entry(repo, check) else {
            return Taken::NotTaken(found);
        };
        let gone = entry
            .places
            .iter()
            .filter(|p| !found.0.iter().any(|f| &f.place == *p))
            .cloned()
            .collect();
        let (old, new) = found
            .0
            .into_iter()
            .partition(|f| entry.places.contains(&f.place));
        Taken::Sorted(Sorted {
            new: Findings(new),
            old: Findings(old),
            gone,
        })
    }
}

impl Ratchet for Stock {
    fn loosened_since(&self, base: &Self) -> Vec<Loosening> {
        let mut out = Vec::new();
        for old in &base.entries {
            let name = format!("{} {}", old.repo.0, old.check.text());
            let Some(new) = self.entry(old.id, old.check) else {
                out.push(Loosening(format!("{name}: entry removed (reopens it)")));
                continue;
            };
            for p in new.places.iter().filter(|p| !old.places.contains(p)) {
                out.push(Loosening(format!(
                    "{name}: place added: {} {}",
                    p.krate.0, p.item.0
                )));
            }
        }
        out
    }

    fn notes_since(&self, base: &Self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| base.entry(e.id, e.check).is_none())
            .map(|e| {
                format!(
                    "{} {}: stock taken ({} places)",
                    e.repo.0,
                    e.check.text(),
                    e.places.len()
                )
            })
            .collect()
    }
}
