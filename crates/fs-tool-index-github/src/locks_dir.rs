//! Pattern: Adapter (a folder of `<repo>.lock` files, one `Cargo.lock` per live repo, read into the keep set of the prune rule).

use std::path::Path;

use fs_tool_index_generator::Locked;

/// The biggest lock file that is read (a real lock of the org is far below it).
const MAX_LOCK_BYTES: u64 = 8 * 1024 * 1024;

/// Reads every `<repo>.lock` of `dir`. Strict on purpose: a symlink, a sub folder, a file with another name, a file over [`MAX_LOCK_BYTES`] and a file
/// that is no lock are all errors, because a lock that is skipped silently would only make the keep set smaller and the pruning bigger.
///
/// # Errors
/// The folder or a file cannot be read, or an entry is not a plain `.lock` file that parses.
pub fn read_locks_dir(dir: &Path) -> Result<Locked, String> {
    let mut locked = Locked::default();
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        names.push(entry.path());
    }
    names.sort();
    for path in names {
        let shown = path.display().to_string();
        let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("{shown}: {e}"))?;
        // exactly the extension `lock` (a name that is only `.lock` has no extension, `X.LOCK` is another name)
        let is_lock = path.extension().is_some_and(|e| e == "lock");
        if !meta.is_file() || !is_lock {
            return Err(format!("{shown}: not a plain <repo>.lock file"));
        }
        if meta.len() > MAX_LOCK_BYTES {
            return Err(format!("{shown}: over {MAX_LOCK_BYTES} bytes"));
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{shown}: {e}"))?;
        locked
            .add_lock(&text)
            .map_err(|why| format!("{shown}: {why}"))?;
    }
    Ok(locked)
}
