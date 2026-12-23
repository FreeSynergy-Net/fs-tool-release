//! Pattern: Specification (the arguments of `fs-ci retired-count`).

use std::path::{Path, PathBuf};

use clap::Args;

/// Arguments of `fs-ci retired-count`.
#[derive(Args, Debug)]
pub struct RetiredCountArgs {
    /// Where the checkouts are: one line `Owner/name<TAB>checkout folder` per repo; `#` starts a comment. The file is CHECKED against the org
    /// listing (every non-archived `fs-*` repo must have a line, every line must be a repo of the listing, the origin URL of the checkout must be
    /// the repo); the archived flag comes from the listing, never from the file.
    #[arg(long)]
    pub(super) repos: PathBuf,
    /// The `gh` that lists the org (default: `gh` on the path).
    #[arg(long, default_value = "gh")]
    pub(super) gh: PathBuf,
    /// Count only this old name (repeatable): the request to delete ONE pointer folder reads its own count. Without it every name of the list is counted.
    #[arg(long = "name")]
    pub(super) only: Vec<String>,
    /// Write the doc mentions per repo and old name (`repo<TAB>name<TAB>count`) to this file: the list the wave commits clean.
    #[arg(long)]
    pub(super) doc_list: Option<PathBuf>,
    /// Tests only (`cfg(test)`, never compiled into a shipped binary): the folder whose `<Owner>/<name>` subfolders are the origins.
    #[cfg(test)]
    #[arg(long, hide = true)]
    origin_root: Option<PathBuf>,
}

impl RetiredCountArgs {
    /// The arguments for a test (`cfg(test)` only).
    #[cfg(test)]
    #[doc(hidden)]
    #[must_use]
    pub fn for_test(repos: PathBuf, gh: PathBuf, origin_root: PathBuf) -> Self {
        Self {
            repos,
            gh,
            only: Vec::new(),
            doc_list: None,
            origin_root: Some(origin_root),
        }
    }

    /// The same arguments counting only these old names (`cfg(test)` only).
    #[cfg(test)]
    #[doc(hidden)]
    #[must_use]
    pub fn only(mut self, names: &[&str]) -> Self {
        self.only = names.iter().map(|n| (*n).to_string()).collect();
        self
    }

    /// The same arguments writing the doc list to `path` (`cfg(test)` only).
    #[cfg(test)]
    #[doc(hidden)]
    #[must_use]
    pub fn doc_list(mut self, path: PathBuf) -> Self {
        self.doc_list = Some(path);
        self
    }

    /// The test folder of the origins; the shipped binary has none (the host is always github.com).
    pub(super) fn origin_root(&self) -> Option<&Path> {
        #[cfg(test)]
        {
            self.origin_root.as_deref()
        }
        #[cfg(not(test))]
        {
            let _ = self;
            None
        }
    }
}
