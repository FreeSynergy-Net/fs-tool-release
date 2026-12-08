//! Pattern: Composite (a repo is its crates, a crate is its parsed source files; read and parsed once, every check looks at the same tree).

use std::path::Path;

use super::names::{CrateName, Reason, RepoId, RepoName, SourcePath};

/// One parsed file (adapter over `syn::File`).
pub struct SourceFile {
    path: SourcePath,
    tree: syn::File,
}

impl SourceFile {
    /// Where it lies.
    #[must_use]
    pub fn path(&self) -> &SourcePath {
        &self.path
    }

    /// The syntax tree.
    #[must_use]
    pub fn tree(&self) -> &syn::File {
        &self.tree
    }
}

/// One crate of the repo. Sources and tests are apart: `kit-run` looks only into the tests.
pub struct Member {
    name: CrateName,
    sources: Vec<SourceFile>,
    tests: Vec<SourceFile>,
}

impl Member {
    /// Package name.
    #[must_use]
    pub fn name(&self) -> &CrateName {
        &self.name
    }

    /// The files of the library and binaries.
    #[must_use]
    pub fn sources(&self) -> &[SourceFile] {
        &self.sources
    }

    /// Test files and `#[cfg(test)]` modules.
    #[must_use]
    pub fn tests(&self) -> &[SourceFile] {
        &self.tests
    }
}

/// The checkout under inspection.
pub struct Repo {
    id: RepoId,
    name: RepoName,
    members: Vec<Member>,
}

impl Repo {
    /// Reads and parses a checkout (`cargo_metadata` without dependencies, then `syn`); nothing of the repo is built or run.
    ///
    /// # Errors
    /// A manifest or a file cannot be read or parsed (never an empty green repo).
    pub fn read(_dir: &Path, _id: RepoId, _name: RepoName) -> Result<Self, Reason> {
        todo!("AT-2")
    }

    /// Key in the stock list.
    #[must_use]
    pub fn id(&self) -> RepoId {
        self.id
    }

    /// Name for the report.
    #[must_use]
    pub fn name(&self) -> &RepoName {
        &self.name
    }

    /// The crates.
    #[must_use]
    pub fn members(&self) -> &[Member] {
        &self.members
    }
}
