//! Pattern: Decorator (a catalog that also asks the module repo for a tag its file does not list: the git tags are the one source of truth, the list in the file is only what is known without a network).

use std::process::Command;

use crate::catalog_file::FileCatalog;
use crate::kit::{BundleInfo, KitCatalog, ModuleInfo, ModuleSource};

/// Strategy: where the tags of a repo are asked.
pub trait TagSource {
    /// True when `repo` has the tag `v<version>`.
    ///
    /// # Errors
    /// The reason as text when the repo could not be asked (never read as "yes").
    fn has_tag(&self, repo: &str, version: &str) -> Result<bool, String>;
}

/// `git ls-remote` (read only, never asks for a password).
#[derive(Debug, Clone, Copy, Default)]
pub struct GitRemote;

impl TagSource for GitRemote {
    fn has_tag(&self, repo: &str, version: &str) -> Result<bool, String> {
        let out = Command::new("git")
            .args(["ls-remote", "--exit-code", "--tags", "--end-of-options"])
            .arg(repo)
            .arg(format!("refs/tags/v{version}"))
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        // `--exit-code`: 2 means the repo answered and has no such ref
        match out.status.code() {
            Some(0) => Ok(true),
            Some(2) => Ok(false),
            _ => Err(String::from_utf8_lossy(&out.stderr).trim().to_string()),
        }
    }
}

/// The catalog of a file plus the tags of the module repos it names (`repo = ...`).
#[derive(Debug)]
pub struct RepoTags<S = GitRemote> {
    file: FileCatalog,
    source: S,
}

impl<S: TagSource> RepoTags<S> {
    #[must_use]
    pub fn new(file: FileCatalog, source: S) -> Self {
        Self { file, source }
    }
}

impl<S: TagSource> KitCatalog for RepoTags<S> {
    fn module_tagged(&self, name: &str, version: &str) -> bool {
        if self.file.module_tagged(name, version) {
            return true;
        }
        let Some(repo) = self.file.module_repo(name) else {
            return false;
        };
        self.source.has_tag(repo, version).unwrap_or_else(|why| {
            eprintln!("fs-blueprint: cannot ask {repo} for the tag v{version}: {why}");
            false
        })
    }
    fn skeleton_known(&self, version: &str) -> bool {
        self.file.skeleton_known(version)
    }
    fn skeleton_pending(&self, version: &str) -> Vec<String> {
        self.file.skeleton_pending(version)
    }
    fn capability_known(&self, key: &str) -> bool {
        self.file.capability_known(key)
    }
    fn contract_known(&self, key: &str, version: &str) -> bool {
        self.file.contract_known(key, version)
    }
    fn module(&self, name: &str) -> Option<ModuleInfo> {
        self.file.module(name)
    }
    fn module_source(&self, name: &str) -> Option<ModuleSource> {
        self.file.module_source(name)
    }
    fn linked_host(&self) -> Option<ModuleSource> {
        self.file.linked_host()
    }
    fn bundle(&self, name: &str) -> Option<BundleInfo> {
        self.file.bundle(name)
    }
    fn kit_known(&self, name: &str) -> bool {
        self.file.kit_known(name)
    }
    fn basic_known(&self, name: &str) -> bool {
        self.file.basic_known(name)
    }
}
