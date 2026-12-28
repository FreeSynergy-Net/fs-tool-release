//! Pattern: Value object (the arguments of the two index commands).

use std::path::PathBuf;

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct IndexArgs {
    #[command(subcommand)]
    pub(super) command: IndexSub,
}

#[derive(Subcommand, Debug)]
pub(super) enum IndexSub {
    /// Generate the index from the releases of the org and the import list into an empty folder (nothing is written when a repo is red).
    Generate(GenerateArgs),
    /// Fetch every tracked `Cargo.lock` (root and nested) of the default branch of every non-archived org repo into an empty folder as `<repo>.lock` and `<repo>@<folder>.lock` (the folder `generate --locks` reads). A failed call writes nothing.
    FetchLocks(FetchLocksArgs),
    /// Compare two index folders row by row (rc 0 only when every row is equal and at least one row was compared).
    Compare(CompareArgs),
    /// Write `MANIFEST.sha256` over every file of a site root (the `.crate` files included): the one writer of the list for a whole site.
    Manifest(VerifyArgs),
    /// Check a generated site against its `MANIFEST.sha256` (rc 0 only when every listed file has its hash and no file is unlisted).
    Verify(VerifyArgs),
}

#[derive(Args, Debug)]
pub struct GenerateArgs {
    /// The checkout of the tool repo: its `origin/main` holds the data lists (its origin must be the tool repo).
    #[arg(long)]
    pub tool_checkout: PathBuf,
    /// The checkout of the old index with the crate files of the imported versions (`crates/<name>/<name>-<version>.crate`).
    #[arg(long)]
    pub old_index: PathBuf,
    /// A private folder (mode 0700) for the downloads of this run.
    #[arg(long)]
    pub scratch: PathBuf,
    /// The folder the index files are written to: it must be empty or missing.
    #[arg(long)]
    pub out: PathBuf,
    /// A folder of `<repo>.lock` files (every tracked `Cargo.lock`, root and nested, of every live repo): with it the index keeps only the versions a lock names and the newest
    /// of every compatible series. Without it the index holds every version. A folder that names no version is red.
    #[arg(long, requires_all = ["served", "dropped_in"])]
    pub locks: Option<PathBuf>,
    /// The index that was DEPLOYED last (a folder of index files: the pruned one the site serves): every row in it stays and may neither vanish nor change.
    /// `--locks` needs it: the first deploy passes an empty folder, never nothing (a run that forgets it would prune without the deployed-row guard).
    #[arg(long, requires = "locks")]
    pub served: Option<PathBuf>,
    /// The dropped file of the earlier runs (`--dropped-out`): a version it names may not come back with another checksum. `--locks` needs it: the first deploy passes an empty file.
    #[arg(long, requires = "locks")]
    pub dropped_in: Option<PathBuf>,
    /// A file to write the `[[crate]]` entries (name, version, sha256) of every imported version of the index to, for the import list of the publish
    /// repo. It must not exist yet.
    #[arg(long)]
    pub import_triples: Option<PathBuf>,
    /// A file to write the dropped versions to (`name`, `version`, `sha256`, TAB separated, sorted): what `--locks` left out, for `compare --dropped`. It must
    /// not exist yet.
    #[arg(long)]
    pub dropped_out: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct FetchLocksArgs {
    /// The folder the `<repo>.lock` files are written to: it must be empty or missing.
    #[arg(long)]
    pub out: PathBuf,
}

#[derive(Args, Debug)]
pub struct CompareArgs {
    /// The generated folder.
    pub generated: PathBuf,
    /// The reference folder (a checkout of the old index).
    pub reference: PathBuf,
    /// The expected additions (`data/expected-additions.toml`): generated-only rows are accepted ONLY when listed there with the same checksum; a listed
    /// entry that was not generated or that the reference already holds is red. Without it no generated-only row is accepted.
    #[arg(long)]
    pub additions: Option<PathBuf>,
    /// The dropped list written by `generate --dropped-out`: a reference-only row is accepted ONLY when it is listed there with the checksum the reference
    /// holds; a listed row that the generated folder holds, or that the reference lacks, is red.
    #[arg(long)]
    pub dropped: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct VerifyArgs {
    /// The folder of the site: it holds `MANIFEST.sha256` in its root.
    pub site: PathBuf,
}
