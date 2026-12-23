//! Pattern: Derived view (the import path of R0: old versions enter the index with the bytes of the old index, but every row is built from
//! the `.crate` itself and its checksum is recomputed, never trusted from the list).

use std::collections::BTreeMap;

use crate::release::Lists;
use crate::row::{file_text, path_of, valid_name, Row};

/// One old version that enters by the import path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRow {
    /// Crate name.
    pub name: String,
    /// Version.
    pub version: String,
    /// The checksum the old index (and so every existing lock file) holds.
    pub sha256: String,
}

/// Where the `.crate` bytes of an import come from (the old `dl` URL in a run, a folder in a test).
pub trait CrateFiles {
    /// The bytes of `<name>-<version>.crate`, or `None` when it is not there.
    fn bytes(&self, name: &str, version: &str) -> Option<Vec<u8>>;
}

/// The result of the import path of one run.
#[derive(Debug, Default)]
pub struct ImportReport {
    /// Index files by path, byte-stable.
    pub files: BTreeMap<String, String>,
    /// Imports that got NO row, with the reason.
    pub refused: BTreeMap<(String, String), String>,
    /// The rows behind `files`, by crate name, in file order.
    pub rows: BTreeMap<String, Vec<Row>>,
}

/// The index of the imported old versions, read from the crate files themselves.
#[must_use]
pub fn generate_imports(
    imports: &[ImportRow],
    files: &dyn CrateFiles,
    lists: &Lists,
    previous: &BTreeMap<(String, String), Row>,
) -> ImportReport {
    let mut report = ImportReport::default();
    let mut rows: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    let mut listed = std::collections::BTreeSet::new();
    for imp in imports {
        let key = (imp.name.clone(), imp.version.clone());
        if !listed.insert(key.clone()) {
            report
                .refused
                .entry(key)
                .or_insert_with(|| "listed twice in the import list".into());
            continue;
        }
        if Lists::has(&lists.skips, &imp.name, &imp.version) {
            continue;
        }
        match one(imp, files, lists, previous) {
            Ok(row) => rows.entry(imp.name.clone()).or_default().push(row),
            Err(why) => {
                report.refused.insert(key, why);
            }
        }
    }
    for (name, mut list) in rows {
        list.sort_by(|a, b| version_order(&a.vers, &b.vers));
        let text = file_text(&list);
        report.files.insert(path_of(&name), text);
        report.rows.insert(name, list);
    }
    report
}

fn one(
    imp: &ImportRow,
    files: &dyn CrateFiles,
    lists: &Lists,
    previous: &BTreeMap<(String, String), Row>,
) -> Result<Row, String> {
    if !valid_name(&imp.name) {
        return Err("the name is not a valid crate name".into());
    }
    let bytes = files
        .bytes(&imp.name, &imp.version)
        .ok_or("the .crate file is missing")?;
    let own = if lists.own_registries.is_empty() {
        crate::manifest::default_own_registries()
    } else {
        lists.own_registries.clone()
    };
    let mut row = crate::manifest::row_from_crate_with(&bytes, &own)?;
    if row.cksum != imp.sha256 {
        return Err(format!(
            "the recomputed sha256 {} differs from the listed one",
            row.cksum
        ));
    }
    if row.name != imp.name || row.vers != imp.version {
        return Err(format!("the crate says {} {}", row.name, row.vers));
    }
    if let Some(old) = previous.get(&(imp.name.clone(), imp.version.clone())) {
        if old.cksum != row.cksum {
            return Err(
                "a row with another checksum exists: a written version is never rewritten".into(),
            );
        }
    }
    // An import keeps the old row as it was: the old index never carried `rust_version`; new attested rows do (decision for the advisors).
    row.rust_version = None;
    row.yanked = Lists::has(&lists.yanks, &imp.name, &imp.version);
    Ok(row)
}

/// Semver order, the text order for what is not semver (so the order is total and stable).
pub(crate) fn version_order(a: &str, b: &str) -> std::cmp::Ordering {
    match (semver::Version::parse(a), semver::Version::parse(b)) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        _ => a.cmp(b),
    }
}
