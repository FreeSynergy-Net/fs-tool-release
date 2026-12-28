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
    /// The signed transparency-log time of THIS asset's attestation (never the tagger date).
    pub attested_at: u64,
    /// The workflow run that attested it (`runInvocationURI` of the certificate, with its attempt): every asset of one release comes from ONE run.
    pub run_uri: String,
}

/// One release of a repo (an annotated tag and its assets).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The repo.
    pub repo: RepoFacts,
    /// The tag.
    pub tag: String,
    /// The 40-hex sha of the commit the annotated tag points to (the attestation must name exactly this source commit).
    pub tag_commit: String,
    /// The earliest `attested_at` of its assets (derived by the release objects; decides who carried a name FIRST).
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
    /// `Ok` only when every floor holds; it carries the 40-hex commit of the signer workflow that attested the asset (it goes into the provenance of
    /// the class file). The `Err` names the floor that failed.
    ///
    /// # Errors
    /// The failed floor, in words, for the run report.
    fn verified(&self, release: &Release, asset: &Asset) -> Result<String, String>;
}

/// One version named in a data list (a yank or a skip) with the reason a human gave.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ListedVersion {
    /// Crate name.
    pub name: String,
    /// Version.
    pub version: String,
    /// Why (a check, not a floor).
    pub reason: String,
}

/// A name that moves from one repo to another, from a version on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transfer {
    /// Crate name.
    pub name: String,
    /// The repo that carried it (`Owner/name`).
    pub from: String,
    /// The repo that carries it from `from_version` on.
    pub to: String,
    /// The first version the new repo may write.
    pub from_version: String,
}

/// Whether a crate name is security-listed (the ONE list `data/security-list.toml`, read by the adapter; the generator never has a second list).
pub trait SecurityNames {
    /// `true` when the name is listed (a prefix, a name), or its repo is listed (`repo_slug` is `Owner/name`; a listed repo lists every crate it
    /// releases), or when the list could not be read (fail closed).
    fn lists(&self, name: &str, repo_slug: &str) -> bool;
}

/// The data lists the floors let a human change (each change needs two advisor rows; read from origin/main by the command).
#[derive(Clone, Debug, Default)]
pub struct Lists {
    /// Names that move from one repo to another from a version on.
    pub transfers: Vec<Transfer>,
    /// Versions that are yanked.
    pub yanks: Vec<ListedVersion>,
    /// Releases that get NO row.
    pub skips: Vec<ListedVersion>,
    /// Old versions that enter by the import path (R0 result): `data/crate-import.toml`.
    pub imports: Vec<ImportRow>,
    /// Registries that count as OURS (from `data/registry-address.toml`; empty: none, a dependency that names our registry is then judged like a foreign one).
    pub own_registries: Vec<String>,
    /// Security names and the one repo that may carry each (`data/crate-owners-pinned.toml`).
    pub pinned: Vec<crate::data_lists::PinnedOwner>,
    /// Foreign registries a NEW row may name besides crates.io (the `allowed-sources` list as data); a dependency from any other registry is refused.
    pub allowed_registries: Vec<String>,
}

impl Lists {
    /// Whether `(name, version)` is listed in `list`.
    pub(crate) fn has(list: &[ListedVersion], name: &str, version: &str) -> bool {
        list.iter().any(|l| l.name == name && l.version == version)
    }
}
