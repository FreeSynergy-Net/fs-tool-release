//! Pattern: Adapter (the list of tracked files comes from git, the rest of the crate only sees paths; a failed listing is an error, never an empty list).

use std::path::Path;
use std::process::Command;

/// The tracked files of the repo at `root`, relative, with `/`.
///
/// # Errors
/// The text of the failure when git cannot list them (the repo kind is then unknown, never guessed).
pub fn tracked(root: &Path) -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .map_err(|error| format!("git ls-files could not run: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The tracked files that are symbolic links (git mode 120000), relative, with `/`: Windows writes them as plain text files, and reading them follows the link.
///
/// # Errors
/// The text of the failure when git cannot list them.
pub fn symlinks(root: &Path) -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-s", "-z"])
        .output()
        .map_err(|error| format!("git ls-files -s could not run: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git ls-files -s failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter_map(|entry| {
            entry
                .strip_prefix("120000 ")
                .and_then(|rest| rest.split_once('\t'))
                .map(|(_, path)| path.to_owned())
        })
        .collect())
}
