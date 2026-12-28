//! Pattern: Adapter (the `.crate` files of the old index checkout, `crates/<name>/<name>-<version>.crate`, as the crate bytes of the import path).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

/// Files of the old index repo that are not index files.
const NOT_INDEX: [&str; 8] = [
    "MANIFEST.sha256",
    "crates-class.tsv",
    "README.md",
    "CHECKLIST.md",
    "LICENSE",
    "allowed-sources.txt",
    ".gitignore",
    ".gitattributes",
];

fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        let rel = path
            .strip_prefix(base)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned();
        let kind = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .file_type();
        if kind.is_symlink() {
            continue; // a link is never followed: it could point out of the folder or round in a circle
        }
        if kind.is_dir() {
            if !matches!(rel.as_str(), ".git" | "crates" | ".github") {
                walk(base, &path, out)?;
            }
        } else if !NOT_INDEX.contains(&rel.as_str()) {
            out.insert(
                rel.clone(),
                std::fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?,
            );
        }
    }
    Ok(())
}

/// The index files of a checkout or of a generated folder, by path (the repo files, `crates/`, `.git` and `.github` are left out).
///
/// # Errors
/// A folder or a file that cannot be read.
pub fn read_index_dir(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut index = BTreeMap::new();
    walk(dir, dir, &mut index)?;
    Ok(index)
}
