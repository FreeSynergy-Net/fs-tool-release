//! Pattern: Facade: the view of the repos found (`repo_links.rs`): a folder of symlinks, never a place to commit.

use crate::repo_links::{Scan, MARKER};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// What a `view` run did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Viewed {
    /// Links made: display, target.
    pub linked: Vec<(String, PathBuf)>,
    /// Links of an earlier run that the scan no longer finds, removed.
    pub removed: Vec<String>,
}

/// True when `path` or a parent of it holds a `.git`.
fn in_work_tree(path: &Path) -> bool {
    path.ancestors().any(|d| d.join(".git").exists())
}

/// Makes the view in `folder`.
///
/// # Errors
/// A refusal text: the folder lies in a git work tree, is not empty and not made by this command, holds a real file or folder where a link must stand.
pub fn view(scan: &Scan, folder: &Path) -> Result<Viewed, String> {
    fs::create_dir_all(folder).map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
    let folder = fs::canonicalize(folder)
        .map_err(|e| format!("cannot resolve {}: {e}", folder.display()))?;
    if in_work_tree(&folder) {
        return Err(format!(
            "{} is inside a git work tree: the view is links only and never committed",
            folder.display()
        ));
    }
    let marker = folder.join(MARKER);
    let empty = fs::read_dir(&folder)
        .map_err(|e| format!("cannot read {}: {e}", folder.display()))?
        .next()
        .is_none();
    if !empty && !marker.is_file() {
        return Err(format!(
            "{} is not empty and carries no {MARKER}: it is not a view folder of this command",
            folder.display()
        ));
    }
    fs::write(
        &marker,
        "Made by `fs-release-chain repo-links view`: links only, never commit here.\n",
    )
    .map_err(|e| format!("cannot write the marker: {e}"))?;
    let mut done = Viewed::default();
    let wanted: BTreeSet<&str> = scan
        .repos
        .iter()
        .map(|f| f.record.display.as_str())
        .collect();
    // links of an earlier run that the scan no longer finds (only symlinks; a real file or folder is never touched)
    for item in fs::read_dir(&folder).map_err(|e| e.to_string())?.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if item.file_type().is_ok_and(|t| t.is_symlink()) && !wanted.contains(name.as_str()) {
            fs::remove_file(item.path()).map_err(|e| e.to_string())?;
            done.removed.push(name);
        }
    }
    for f in &scan.repos {
        if f.path.to_string_lossy().chars().any(char::is_control) {
            continue;
        }
        let link = folder.join(&f.record.display);
        match fs::symlink_metadata(&link) {
            Ok(m) if m.file_type().is_symlink() => {
                fs::remove_file(&link).map_err(|e| e.to_string())?;
            }
            Ok(_) => {
                return Err(format!(
                    "{} is a real file or folder, not a link: nothing is removed",
                    link.display()
                ));
            }
            Err(_) => {}
        }
        symlink(&f.path, &link)?;
        done.linked.push((f.record.display.clone(), f.path.clone()));
    }
    Ok(done)
}

#[cfg(unix)]
fn symlink(target: &Path, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link)
        .map_err(|e| format!("cannot link {}: {e}", link.display()))
}

#[cfg(not(unix))]
fn symlink(_target: &Path, link: &Path) -> Result<(), String> {
    Err(format!(
        "cannot link {}: the view is made on Linux only",
        link.display()
    ))
}
