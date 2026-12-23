//! Pattern: Facade (what the pointer gate reads and edits in the workspace root: version, the folder of a crate, the `members` glob).

use std::fs;
use std::path::Path;

use crate::crate_names::manifests;

/// `[workspace.package] version` of the root manifest.
///
/// # Errors
/// No root manifest or no workspace version (a pointer takes `version.workspace = true`).
pub fn version(root: &Path) -> Result<String, String> {
    let t = table(&root.join("Cargo.toml"))?;
    t.get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "Cargo.toml has no [workspace.package] version".into())
}

fn table(path: &Path) -> Result<toml::Table, String> {
    fs::read_to_string(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .parse()
        .map_err(|e| format!("{}: not TOML ({e})", path.display()))
}

/// Folder (relative to `root`, no slash at the end, empty = the root) of the crate `name`, and the names of its features except `default`.
///
/// # Errors
/// No manifest of the checkout holds the crate.
pub fn find(root: &Path, name: &str, skip_dir: &str) -> Result<(String, Vec<String>), String> {
    for m in manifests(root)? {
        if m.package.as_deref() == Some(name) && !m.rel.starts_with(skip_dir) {
            let dir = m.rel.trim_end_matches("Cargo.toml").trim_end_matches('/');
            let t = table(&root.join(&m.rel))?;
            let feats = t
                .get("features")
                .and_then(toml::Value::as_table)
                .map_or_else(Vec::new, |f| {
                    f.keys().filter(|k| *k != "default").cloned().collect()
                });
            return Ok((dir.to_string(), feats));
        }
    }
    Err(format!(
        "no crate `{name}` in this workspace (the pointer cannot depend on it by path)"
    ))
}

/// Is the glob of the member folder (`<members_dir>/*`) in `members`?
///
/// # Errors
/// The root manifest cannot be read.
pub fn has_glob(root: &Path, members_dir: &str) -> Result<bool, String> {
    let glob = format!("{members_dir}/*");
    Ok(table(&root.join("Cargo.toml"))?
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(toml::Value::as_array)
        .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(glob.as_str()))))
}

/// Add the glob to `members` by a text edit (the rest of the file stays as it is). Done already = nothing changes.
///
/// # Errors
/// The root manifest has no `members = [...]` array.
pub fn add_glob(root: &Path, members_dir: &str) -> Result<bool, String> {
    if has_glob(root, members_dir)? {
        return Ok(false);
    }
    let path = root.join("Cargo.toml");
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let start = text
        .find("members")
        .and_then(|i| text[i..].find('[').map(|j| i + j))
        .ok_or("Cargo.toml has no `members = [` array")?;
    let end = text[start..]
        .find(']')
        .map(|j| start + j)
        .ok_or("the members array is not closed")?;
    let body = &text[start + 1..end];
    let item = format!("\"{members_dir}/*\"");
    let kept = body.trim_end().trim_end_matches(',');
    let new_body = match (body.contains('\n'), kept.trim().is_empty()) {
        (_, true) => item,
        (true, false) => format!("{kept},\n    {item},\n"),
        (false, false) => format!("{kept}, {item}"),
    };
    let edited = format!("{}{}{}", &text[..=start], new_body, &text[end..]);
    fs::write(&path, edited).map_err(|e| e.to_string())?;
    Ok(true)
}
