//! Pattern: Composite (a repo is its crates, a crate is its parsed source files; read and parsed once, every check looks at the same tree).

use std::collections::BTreeMap;
use std::path::Path;

use crate::manifest;
use crate::names::{CrateName, Reason, RepoId, RepoName, SourcePath};

/// One parsed file (adapter over `syn::File`).
pub struct SourceFile {
    pub(crate) path: SourcePath,
    pub(crate) tree: syn::File,
    /// Module path inside the crate (`src/a/b.rs` = `a`, `b`).
    pub(crate) module: Vec<String>,
    /// Lies in a folder with a valid `locks/<name>.sha256`.
    pub(crate) frozen: bool,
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

    /// Module path inside the crate.
    #[must_use]
    pub fn module(&self) -> &[String] {
        &self.module
    }
}

/// One crate of the repo.
pub struct Member {
    pub(crate) name: CrateName,
    pub(crate) library: bool,
    pub(crate) sources: Vec<SourceFile>,
    pub(crate) tests: Vec<SourceFile>,
    /// Dependency name as written in code -> package name (both with `_`).
    pub(crate) renames: BTreeMap<String, String>,
}

impl Member {
    /// Package name.
    #[must_use]
    pub fn name(&self) -> &CrateName {
        &self.name
    }

    /// `Some` with the library root when the crate has a library target.
    #[must_use]
    pub fn library(&self) -> Option<&CrateName> {
        self.library.then_some(&self.name)
    }

    /// The files under `src/` (their `#[cfg(test)]` modules are inside).
    #[must_use]
    pub fn sources(&self) -> &[SourceFile] {
        &self.sources
    }

    /// The files under `tests/`.
    #[must_use]
    pub fn tests(&self) -> &[SourceFile] {
        &self.tests
    }

    /// The package behind a crate root written in code.
    pub(crate) fn package(&self, root: &str) -> String {
        match root {
            "crate" | "self" | "super" => self.name.normal(),
            other => self
                .renames
                .get(other)
                .cloned()
                .unwrap_or_else(|| other.to_owned()),
        }
    }
}

/// The checkout under inspection.
pub struct Repo {
    root: std::path::PathBuf,
    id: RepoId,
    name: RepoName,
    members: Vec<Member>,
}

impl Repo {
    /// Reads the manifests and parses the files of a checkout. No process is started: nothing of the repo is built or run.
    ///
    /// # Errors
    /// A manifest or a file cannot be read or parsed, or there is no crate at all (never an empty green repo).
    pub fn read(dir: &Path, id: RepoId, name: RepoName) -> Result<Self, Reason> {
        let members = manifest::members(dir)?;
        if members.is_empty() {
            return Err(Reason(format!("{}: no crate found", dir.display())));
        }
        Ok(Self {
            root: dir.to_path_buf(),
            id,
            name,
            members,
        })
    }

    /// The folder of the checkout (for the checks that read files other than Rust sources).
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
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
