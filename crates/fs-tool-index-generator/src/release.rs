//! Pattern: Value object (the facts of a release and the data lists; the traits are the only doors to the outside world).

use crate::import::ImportRow;

/// The facts of a source repo the floors read (owner, id, fork, archived).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoFacts {
    /// `Owner/name`.
    pub slug: String,
    /// The numeric id (never changes for a repo).
    pub id: u64,
    /// A fork never gets a row.
    pub fork: bool,
    /// An archived repo never gets a row.
    pub archived: bool,
}

/// One `.crate` asset of a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    /// Crate name.
    pub name: String,
    /// Crate version.
    pub version: String,
    /// sha256 of the downloaded asset, recomputed by the downloader.
    pub sha256: String,
}

/// One release of a repo (an annotated tag and its assets).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The repo.
    pub repo: RepoFacts,
    /// The tag.
    pub tag: String,
    /// The signed transparency-log time of the attestation (never the tagger date): decides who carried a name FIRST.
    pub attested_at: u64,
    /// The assets.
    pub assets: Vec<Asset>,
}

/// What the world offers: every release of every repo of the org.
pub trait Releases {
    /// All releases (any order: the generator sorts).
    fn all(&self) -> Vec<Release>;
}

/// Whether one asset has a valid attestation (signer, source ref, commit, digest: all floors of 17.2 behind this one question).
pub trait Attestations {
    /// `true` only when every floor holds.
    fn verified(&self, release: &Release, asset: &Asset) -> bool;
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
    /// Registries that count as OURS (empty: the defaults of `default_own_registries`).
    pub own_registries: Vec<String>,
}

impl Lists {
    /// Whether `(name, version)` is listed in `list`.
    pub(crate) fn has(list: &[(String, String, String)], name: &str, version: &str) -> bool {
        list.iter().any(|(n, v, _)| n == name && v == version)
    }
}
