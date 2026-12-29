//! Pattern: Specification (what a pruned run must keep besides the locks: every row the last deployed index served, and the memory of what earlier runs dropped).

use std::collections::{BTreeMap, BTreeSet};

use fs_tool_index_generator::{DroppedRow, Locked, Report, Row};

use crate::write_index::RunError;

type Key = (String, String);

/// The inputs of a pruned run.
#[derive(Clone, Debug, Default)]
pub struct Pruning {
    /// The versions the locks of the live repos name.
    pub locked: Locked,
    /// The rows of the index that was DEPLOYED last (the pruned one): every one of them stays, and none of them may vanish or change.
    pub served: BTreeMap<Key, Row>,
    /// The versions earlier runs dropped, with their checksum: no row of this run may carry another checksum for them.
    pub remembered: Vec<DroppedRow>,
}

impl Pruning {
    /// A pruning by locks alone (the first run: nothing was served from the new index yet).
    #[must_use]
    pub fn new(locked: Locked) -> Self {
        Self {
            locked,
            ..Self::default()
        }
    }
}

/// The rows the run measures itself against, and the keys that must still be produced.
#[derive(Debug)]
pub struct Guards {
    /// The old index, the served rows and (checksum only) the remembered dropped rows.
    pub previous: BTreeMap<Key, Row>,
    /// The versions that may not vanish from the run: the old index and the served rows (a remembered dropped row may be gone for good).
    pub required: BTreeSet<Key>,
}

/// Joins the old index with what a pruning remembers.
///
/// # Errors
/// A served or remembered row that has another checksum than the old index or than each other.
pub fn guards(old: BTreeMap<Key, Row>, pruning: Option<&Pruning>) -> Result<Guards, RunError> {
    let mut required: BTreeSet<Key> = old.keys().cloned().collect();
    let mut previous = old;
    let Some(p) = pruning else {
        return Ok(Guards { previous, required });
    };
    for (key, row) in &p.served {
        if previous.get(key).is_some_and(|o| o.cksum != row.cksum) {
            return Err(RunError::Red(format!(
                "RED, nothing written: the served row {} {} has another checksum than the old index",
                key.0, key.1
            )));
        }
        required.insert(key.clone());
        previous.insert(key.clone(), row.clone());
    }
    for d in &p.remembered {
        let key = (d.name.clone(), d.version.clone());
        match previous.get(&key) {
            Some(row) if row.cksum != d.sha256 => {
                return Err(RunError::Red(format!(
                    "RED, nothing written: {} {} was dropped with another checksum than the one now known",
                    d.name, d.version
                )))
            }
            Some(_) => {}
            None => {
                previous.insert(key, Row::new(&d.name, &d.version, &d.sha256));
            }
        }
    }
    Ok(Guards { previous, required })
}

/// The keep set of the prune rule: the locks and every served version.
#[must_use]
pub fn keep_set(pruning: &Pruning) -> Locked {
    let mut keep = pruning.locked.clone();
    for (name, version) in pruning.served.keys() {
        keep.hold(name, version);
    }
    keep
}

/// The dropped list after a run: what earlier runs dropped and this run dropped, without the versions that are in the files of this run.
///
/// # Errors
/// The same version is remembered and dropped now with two checksums (nothing is written; the next run would refuse the file anyway).
pub fn dropped_list(
    pruning: Option<&Pruning>,
    kept: &Report,
    dropped: Vec<DroppedRow>,
) -> Result<Vec<DroppedRow>, RunError> {
    let mut all = pruning.map(|p| p.remembered.clone()).unwrap_or_default();
    all.extend(dropped);
    let mut seen: BTreeMap<Key, &str> = BTreeMap::new();
    for d in &all {
        let key = (d.name.clone(), d.version.clone());
        if seen
            .insert(key, &d.sha256)
            .is_some_and(|old| old != d.sha256)
        {
            return Err(RunError::Red(format!(
                "RED, nothing written: {} {} is dropped with two checksums",
                d.name, d.version
            )));
        }
    }
    all.retain(|d| {
        !kept
            .rows
            .get(&d.name)
            .is_some_and(|rows| rows.iter().any(|r| r.vers == d.version))
    });
    all.sort();
    all.dedup();
    Ok(all)
}
