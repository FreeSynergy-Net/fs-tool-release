//! Pattern: Adapter (the tracked files of the repo folder as spec files at their places in a program package; no rule of the package lives here, the spec check decides).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use fs_lib_package_spec::SpecFile;

/// The folder of the licence files of a package, below the shared licence folder.
const LICENSES: &str = "/usr/share/licenses";

/// The tracked files of the repo at `root`, relative, with `/`.
fn tracked(root: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z"])
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git ls-files failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The files of the program package `package` (program `name`): program.toml, the named frontend descriptions, the folders `texts/` and `icons/`, and the two licence files, with the folders they need.
///
/// # Errors
/// A text naming the missing or unreadable file.
pub fn collect(
    root: &Path,
    package: &str,
    name: &str,
    descriptions: &[String],
) -> Result<Vec<SpecFile>, String> {
    let base = format!("/usr/share/freesynergy/programs/{name}");
    let tracked = tracked(root)?;
    let mut wanted: Vec<(String, String)> =
        vec![("program.toml".to_owned(), format!("{base}/program.toml"))];
    for path in descriptions {
        wanted.push((path.clone(), format!("{base}/{path}")));
    }
    for path in &tracked {
        if path.starts_with("texts/") || path.starts_with("icons/") {
            wanted.push((path.clone(), format!("{base}/{path}")));
        }
    }
    for licence in ["LICENSE-APACHE", "LICENSE-MIT"] {
        if tracked.iter().any(|p| p == licence) {
            wanted.push((
                licence.to_owned(),
                format!("{LICENSES}/{package}/{licence}"),
            ));
        }
    }
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    let mut files = Vec::new();
    for (from, dest) in &wanted {
        if !tracked.iter().any(|p| p == from) {
            return Err(format!("{from}: not a tracked file of the repo"));
        }
        let bytes = fs::read(root.join(from)).map_err(|e| format!("{from}: {e}"))?;
        files.push(SpecFile::file(dest, bytes, 0o644, false).map_err(|e| format!("{dest}: {e}"))?);
        let mut parent = dest.as_str();
        while let Some((up, _)) = parent.rsplit_once('/') {
            if up == base || up == format!("{LICENSES}/{package}") {
                dirs.insert(up.to_owned());
                break;
            }
            if !up.starts_with(&base) {
                break;
            }
            dirs.insert(up.to_owned());
            parent = up;
        }
    }
    for dir in dirs {
        files.push(SpecFile::dir(&dir, 0o755).map_err(|e| format!("{dir}: {e}"))?);
    }
    Ok(files)
}
