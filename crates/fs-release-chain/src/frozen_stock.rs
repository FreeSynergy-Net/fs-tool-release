//! Pattern: Memento (the old stock of the gate `frozen-dependency`: the dependencies on a frozen repo that existed before the gate; they are listed, never typed by hand).
//!
//! The stock is the shipped `data/gate-stock.toml` (the one list of the architecture gate; its rule: an entry may only shrink and never vanishes, enforced by the
//! ratchet of `fs-ci gate --list-ratchet`). A place is (frozen repo, crate): no version, no source, no file, so a pin moved by the registry switch does not
//! change it. A repo with an entry has its stock taken: a finding in the list is old (printed as STOCK, no failure), a finding outside it is new (red), a place
//! of the list that is no longer found is gone (printed, to be struck). A repo without an entry has no stock: every finding is red, as before.

use std::collections::BTreeSet;
use std::fmt::Write;

use serde::Deserialize;

use crate::frozen_dependency::Hit;

/// The id of the check in the stock list.
pub const CHECK: &str = "frozen-dependency";

/// The stock shipped with this revision of the tool (never read from the checkout under inspection).
const SHIPPED: &str = include_str!("../../../data/gate-stock.toml");

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    entry: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    repo: String,
    repository_id: u64,
    check: String,
    places: Vec<PlaceRow>,
}

#[derive(Deserialize)]
struct PlaceRow {
    #[serde(rename = "crate")]
    krate: String,
    item: String,
}

/// A place: the frozen repo and the crate of it.
pub type Place = (String, String);

/// The stock of one repo: `None` = not taken.
///
/// The row is found by the repository id when one is given (it stays through a rename), else by the repo name (the part after the owner, case-insensitive).
///
/// # Errors
/// The list does not parse (fail closed), or the repo has two rows of this check.
pub fn old_places(
    text: &str,
    repo: &str,
    repository_id: Option<u64>,
) -> Result<Option<BTreeSet<Place>>, String> {
    let data: Data = toml::from_str(text).map_err(|e| format!("gate-stock.toml: {e}"))?;
    let mut rows = data.entry.into_iter().filter(|r| {
        r.check == CHECK
            && repository_id.map_or_else(
                || {
                    r.repo
                        .rsplit('/')
                        .next()
                        .is_some_and(|n| n.eq_ignore_ascii_case(repo))
                },
                |id| r.repository_id == id,
            )
    });
    let Some(row) = rows.next() else {
        return Ok(None);
    };
    if rows.next().is_some() {
        return Err(format!("gate-stock.toml: {repo} {CHECK} twice"));
    }
    Ok(Some(
        row.places.into_iter().map(|p| (p.krate, p.item)).collect(),
    ))
}

/// The stock shipped with the tool, for one repo.
///
/// # Errors
/// See [`old_places`].
pub fn shipped_places(
    repo: Option<&str>,
    repository_id: Option<u64>,
) -> Result<Option<BTreeSet<Place>>, String> {
    match repo {
        Some(name) => old_places(SHIPPED, name, repository_id),
        None => Ok(None),
    }
}

/// The findings against a stock.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sorted {
    /// Not in the stock (or no place at all, or no stock taken): red.
    pub new: Vec<Hit>,
    /// In the stock: the to-do list, no failure.
    pub old: Vec<Hit>,
    /// In the stock but no longer found: to be struck from the list.
    pub gone: Vec<Place>,
}

/// Sorts the findings. `stock` is `None` when no stock is taken for the repo: everything is new.
#[must_use]
pub fn sort(hits: Vec<Hit>, stock: Option<&BTreeSet<Place>>) -> Sorted {
    let Some(stock) = stock else {
        return Sorted {
            new: hits,
            ..Sorted::default()
        };
    };
    let found: BTreeSet<&Place> = hits.iter().filter_map(|h| h.place.as_ref()).collect();
    let gone = stock
        .iter()
        .filter(|p| !found.contains(p))
        .cloned()
        .collect();
    let (old, new) = hits
        .into_iter()
        .partition(|h| h.place.as_ref().is_some_and(|p| stock.contains(p)));
    Sorted { new, old, gone }
}

/// The entry text of a repo for `data/gate-stock.toml` (written by `--stock-out`, never by hand): its places, one per (frozen repo, crate).
#[must_use]
pub fn entry_text(owner_repo: &str, repository_id: u64, hits: &[Hit]) -> String {
    let places: BTreeSet<&Place> = hits.iter().filter_map(|h| h.place.as_ref()).collect();
    let mut out = format!(
        "[[entry]]\nrepo = \"{owner_repo}\"\nrepository_id = {repository_id}\ncheck = \"{CHECK}\"\n"
    );
    if places.is_empty() {
        out.push_str("places = []\n");
    }
    for (frozen, krate) in places {
        let _ = write!(
            out,
            "\n[[entry.places]]\ncrate = \"{frozen}\"\nitem = \"{krate}\"\n"
        );
    }
    out
}
