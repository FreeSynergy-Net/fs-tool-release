//! Pattern: Derived view (read model) - the attested releases of the source repos are the only truth; the index is a stateless projection of them.
//!
//! `generate` is a PURE function: every side effect (the GitHub API, the downloads, `gh attestation verify`) sits behind the traits [`Releases`] and
//! [`Attestations`], so it is tested with fixtures. The floors of CUT-release-lines section 17.2 are code here, never data; the data lists
//! (owner transfers, pinned owners, yanks, skip, import) only say what the floors let them say.
//! STATE: kit rows first (tests/kit.rs are RED); the generator body follows.

use std::collections::BTreeMap;

/// The facts of a source repo the floors read (owner, id, fork, archived).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoFacts {
    /// `Owner/name`.
    pub slug: String,
    /// The numeric id (never changes for a repo).
    pub id: u64,
    pub fork: bool,
    pub archived: bool,
}

/// One `.crate` asset of a release: what the generator reads from the file itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub version: String,
    /// sha256 of the downloaded asset, recomputed by the downloader.
    pub sha256: String,
}

/// One release of a repo (an annotated tag and its assets).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub repo: RepoFacts,
    pub tag: String,
    /// The signed transparency-log time of the attestation (never the tagger date): decides who carried a name FIRST.
    pub attested_at: u64,
    pub assets: Vec<Asset>,
}

/// What the world offers: every release of every repo of the org.
pub trait Releases {
    /// All releases (any order: the generator sorts).
    fn all(&self) -> Vec<Release>;
}

/// Whether one asset has a valid attestation (signer, source ref, commit, digest: all floors of 17.2 behind this one question).
pub trait Attestations {
    fn verified(&self, release: &Release, asset: &Asset) -> bool;
}

/// A row of the index, as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub vers: String,
    pub cksum: String,
    pub yanked: bool,
}

/// The data lists the floors let a human change (each change needs two advisor rows; read from origin/main by the command).
#[derive(Clone, Debug, Default)]
pub struct Lists {
    /// `(name, from repo, to repo, from version)`.
    pub transfers: Vec<(String, String, String, String)>,
    /// `(name, version, reason)`.
    pub yanks: Vec<(String, String, String)>,
    /// `(name, version, reason)`: releases that get NO row.
    pub skips: Vec<(String, String, String)>,
    /// Old versions that enter by the import path (R0 result): `data/crate-import.toml`.
    pub imports: Vec<ImportRow>,
}

/// The result of one run.
#[derive(Debug, Default)]
pub struct Report {
    /// Index files by path (`config.json` excluded), content byte-stable.
    pub files: BTreeMap<String, String>,
    /// Repos that are RED in this run, with the reason (one bad release never blocks the others).
    pub red: BTreeMap<String, String>,
    /// First appearances of a name (named in the daily report).
    pub first_seen: Vec<String>,
}

/// The index of `world` for `previous` (the rows of the last deployed index: nothing in it may change).
///
/// STUB: the kit rows are red first.
#[must_use]
pub fn generate(
    _world: &dyn Releases,
    _attest: &dyn Attestations,
    _lists: &Lists,
    _previous: &BTreeMap<(String, String), Row>,
) -> Report {
    Report::default()
}

/// The index path of a crate name (Cargo's sparse layout).
#[must_use]
pub fn path_of(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    match n.len() {
        1 => format!("1/{n}"),
        2 => format!("2/{n}"),
        3 => format!("3/{}/{n}", &n[..1]),
        _ => format!("{}/{}/{n}", &n[..2], &n[2..4]),
    }
}

/// One JSON line of a row (stable key order).
#[must_use]
pub fn line_of(row: &Row) -> String {
    format!(
        "{{\"name\":{},\"vers\":{},\"cksum\":{},\"yanked\":{}}}",
        serde_json::Value::String(row.name.clone()),
        serde_json::Value::String(row.vers.clone()),
        serde_json::Value::String(row.cksum.clone()),
        row.yanked
    )
}

/// One old version that enters the index by the IMPORT path (R0): the bytes of the old index are taken as they are, but the row is built from the
/// `.crate` itself and its sha256 is recomputed (floor 2), never trusted from this line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRow {
    pub name: String,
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
    /// Imports that got NO row, with the reason (missing file, checksum mismatch, previous row differs).
    pub refused: BTreeMap<(String, String), String>,
}

/// The index of the imported old versions, read from the crate files themselves.
///
/// STUB: the kit rows are red first.
#[must_use]
pub fn generate_imports(
    _imports: &[ImportRow],
    _files: &dyn CrateFiles,
    _lists: &Lists,
    _previous: &BTreeMap<(String, String), Row>,
) -> ImportReport {
    ImportReport::default()
}

/// How a generated index differs from a reference index (the old git index): one line per differing row, and `config.json` as its OWN
/// line, because its `dl` changes in R3 and must never hide inside "all rows equal".
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// `(name, version)` of every row that is missing, extra or different.
    pub differing_rows: Vec<(String, String)>,
    /// `Some(note)` when `config.json` differs; reported apart.
    pub config_note: Option<String>,
    /// Number of rows compared.
    pub rows: usize,
}

impl Comparison {
    /// All rows equal (the config line does not count, M6).
    #[must_use]
    pub fn rows_equal(&self) -> bool {
        self.differing_rows.is_empty()
    }
}

/// Compare two index folders (path -> content).
///
/// STUB: the kit rows are red first.
#[must_use]
pub fn compare(
    _generated: &BTreeMap<String, String>,
    _reference: &BTreeMap<String, String>,
) -> Comparison {
    Comparison::default()
}
