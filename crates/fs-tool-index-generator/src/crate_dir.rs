//! Pattern: Adapter (the `.crate` files of the old index checkout, `crates/<name>/<name>-<version>.crate`, as the crate bytes of the import path).

use std::path::PathBuf;

use crate::import::CrateFiles;

/// A checkout of the old index whose `crates/` folder holds the crate files of the imported versions.
#[derive(Clone, Debug)]
pub struct CrateDir(pub PathBuf);

impl CrateFiles for CrateDir {
    fn bytes(&self, name: &str, version: &str) -> Option<Vec<u8>> {
        std::fs::read(
            self.0
                .join("crates")
                .join(name)
                .join(format!("{name}-{version}.crate")),
        )
        .ok()
    }
}
