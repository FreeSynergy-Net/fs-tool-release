//! Pattern: Adapter (the Cargo.lock of every live repo of the org, fetched through `gh` into the memory of one run: the input of the prune rule).
//!
//! Every tracked `Cargo.lock` of the DEFAULT branch of every non-archived repo (forks included: their locks can only keep more versions), byte for byte, read
//! from the recursive git tree (a truncated tree is red): `<repo>.lock` for the root lock and `<repo>@<folder, / as @>.lock` for a nested one. A repo without
//! any lock gets no file. Everything else that is not an answer (the listing, the rate limit, a network error, a
//! lock over the size ceiling or that is no lock) fails the WHOLE fetch: a missing lock would only make the keep set smaller and the pruning bigger.

use std::collections::BTreeMap;
use std::path::Path;

use fs_tool_index_generator::Locked;

use crate::collect_error::CollectError;
use crate::download::{check_api_path, valid_slug};
use crate::gh::{run_cleared, Gh};
use crate::releases::{GhReleases, ORG};
use crate::tag_words::{flag, text};

/// The biggest lock that is taken (the same ceiling `read_locks_dir` enforces when it reads the folder back).
const MAX_LOCK_BYTES: usize = 8 * 1024 * 1024;

/// What one fetch found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct FetchedLocks {
    /// `<repo>.lock` (root lock) or `<repo>@<folder, / as @>.lock` (nested lock) -> the `Cargo.lock`, byte for byte.
    pub files: BTreeMap<String, String>,
    /// The non-archived repos that have no `Cargo.lock` on the default branch (no tree or no `Cargo.lock` in it): normal, no file.
    pub no_lock: Vec<String>,
}

/// A bare repo name that is safe as a file name: letters, digits, `.`, `_`, `-`, not `.` or `..`.
fn file_stem(slug: &str) -> Result<&str, String> {
    if !valid_slug(slug) {
        return Err(format!("{slug:?} is not a repo of {ORG}"));
    }
    Ok(slug.rsplit('/').next().unwrap_or(slug))
}

/// A branch name that can sit after `?ref=` without changing the query: letters, digits, `.`, `_`, `-`, `/`; never empty, never `..`.
fn plain_branch(branch: &str) -> bool {
    !branch.is_empty()
        && !branch.contains("..")
        && !branch.starts_with('/')
        && !branch.ends_with('/')
        && branch
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'/'))
}

/// One raw blob through `gh api` (by its sha, so the bytes are the ones of the tree that named them).
fn raw_blob(gh: &Gh, slug: &str, sha: &str) -> Result<String, CollectError> {
    if sha.len() != 40 || !sha.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(CollectError::Red(format!(
            "{slug}: {sha:?} is not a blob sha"
        )));
    }
    let path = format!("repos/{slug}/git/blobs/{sha}");
    check_api_path(&path)?;
    let args = [
        "api",
        "-H",
        "Accept: application/vnd.github.raw",
        path.as_str(),
    ];
    run_cleared(gh.command(&args), &format!("gh api {path}")).map_err(CollectError::CouldNotAsk)
}

/// A tracked lock of a tree: `(path, blob sha, git mode)`.
type TreeLock = (String, String, String);

/// The tree of the default branch, recursive. `None` for a repo that has no tree (HTTP 404, or the 409 of an empty repository): it has no lock.
/// A truncated answer is red: a lock that is not listed would shrink the keep set.
fn tree_of(
    releases: &GhReleases,
    slug: &str,
    branch: &str,
) -> Result<Option<Vec<TreeLock>>, CollectError> {
    let path = format!("repos/{slug}/git/trees/{branch}?recursive=1");
    let tree = match releases.api(&path, false) {
        Ok(tree) => tree,
        Err(CollectError::CouldNotAsk(why))
            if why.contains("HTTP 404") || (why.contains("HTTP 409") && why.contains("empty")) =>
        {
            return Ok(None)
        }
        Err(other) => return Err(other),
    };
    if flag(&tree, "truncated")? {
        return Err(CollectError::Red(format!(
            "{slug}: the tree of {branch} is truncated: a lock could be missing, so the fetch fails"
        )));
    }
    let entries = tree
        .get("tree")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| CollectError::Red(format!("{slug}: the tree has no entries list")))?;
    let mut found = Vec::new();
    for entry in entries {
        let path = text(entry, "path")?;
        if path.rsplit('/').next() != Some("Cargo.lock") {
            continue;
        }
        let (kind, mode) = (text(entry, "type")?, text(entry, "mode")?);
        if kind != "blob" || mode == "120000" {
            return Err(CollectError::Red(format!(
                "{slug}: {path} is a {kind} of mode {mode}, not a plain file: it cannot be counted"
            )));
        }
        found.push((
            path.to_string(),
            text(entry, "sha")?.to_string(),
            mode.to_string(),
        ));
    }
    Ok(Some(found))
}

/// The file name of a lock: `<repo>.lock` for the root lock, `<repo>@<folder of the lock, / as @>.lock` for another one (`@` is in no repo name and in no accepted path, so a name is unambiguous); a path with another character than
/// letters, digits, `.`, `_`, `-`, `/` is red (never a name that could collide or leave the folder).
fn lock_file_name(stem: &str, path: &str) -> Result<String, CollectError> {
    if path == "Cargo.lock" {
        return Ok(format!("{stem}.lock"));
    }
    if !path
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'/'))
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(CollectError::Red(format!(
            "{stem}: the lock path {path:?} is not a plain path"
        )));
    }
    let dir = path.strip_suffix("/Cargo.lock").unwrap_or(path);
    Ok(format!("{stem}@{}.lock", dir.replace('/', "@")))
}

/// Fetches EVERY tracked `Cargo.lock` (the root one and the nested workspaces) of the default branch of every non-archived repo of the org.
///
/// # Errors
/// [`CollectError::CouldNotAsk`] for any failed `gh` call except the 404 of a tree; [`CollectError::Red`] for an empty listing, a repo without a usable
/// name or default branch, a truncated tree, a lock that is a symlink, over the ceiling or no lock, two locks with one file name, or no lock at all.
pub fn fetch_locks(gh: &Gh) -> Result<FetchedLocks, CollectError> {
    let releases = GhReleases::new(gh.clone(), Vec::new());
    let listing = releases.api(&format!("orgs/{ORG}/repos?per_page=100&type=all"), true)?;
    let listed = listing.as_array().map_or(&[][..], Vec::as_slice);
    if listed.is_empty() {
        return Err(CollectError::Red(format!(
            "the org {ORG} lists no repos: an alarm, not an empty fetch"
        )));
    }
    let mut out = FetchedLocks::default();
    for repo in listed {
        if flag(repo, "archived")? {
            continue;
        }
        let slug = text(repo, "full_name")?;
        let stem = file_stem(slug)?;
        let branch = text(repo, "default_branch")?;
        if !plain_branch(branch) {
            return Err(CollectError::Red(format!(
                "{slug}: the default branch {branch:?} is not a plain name"
            )));
        }
        let locks = tree_of(&releases, slug, branch)?.unwrap_or_default();
        if locks.is_empty() {
            out.no_lock.push(stem.to_string());
        }
        for (path, sha, _mode) in locks {
            let name = lock_file_name(stem, &path)?;
            let lock = raw_blob(gh, slug, &sha)?;
            if lock.len() > MAX_LOCK_BYTES {
                return Err(CollectError::Red(format!(
                    "{slug}: {path} is over {MAX_LOCK_BYTES} bytes"
                )));
            }
            Locked::default()
                .add_lock(&lock)
                .map_err(|why| CollectError::Red(format!("{slug}: {path}: {why}")))?;
            if out.files.insert(name.clone(), lock).is_some() {
                return Err(CollectError::Red(format!(
                    "{slug}: two locks make the file name {name}"
                )));
            }
        }
    }
    if out.files.is_empty() {
        return Err(CollectError::Red(
            "no repo of the org has a Cargo.lock: an alarm, not an empty keep set".into(),
        ));
    }
    Ok(out)
}

/// Writes the fetched locks into `out` (empty or missing), all or nothing.
///
/// # Errors
/// The folder is not empty, or a file cannot be written (then `out` does not exist afterwards).
pub fn write_locks(out: &Path, fetched: &FetchedLocks) -> Result<(), String> {
    if out.exists() {
        let mut entries = std::fs::read_dir(out).map_err(|e| format!("{}: {e}", out.display()))?;
        if entries.next().is_some() {
            return Err(format!("the output folder {} is not empty", out.display()));
        }
    }
    crate::write_index::write_files(out, &fetched.files)
}
