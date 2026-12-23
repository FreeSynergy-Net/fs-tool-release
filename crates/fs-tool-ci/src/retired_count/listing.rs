//! Pattern: Specification (the org listing of `retired-count`: which repos exist and which are archived).

use std::path::Path;
use std::process::Command;

/// The org listing: `(slug, archived)` of every repo (`gh api --paginate --slurp`; a failed call is an error, never an empty list).
pub(super) fn org_listing(gh: &Path) -> Result<Vec<(String, bool)>, String> {
    let out = Command::new(gh)
        .args([
            "api",
            "--paginate",
            "--slurp",
            "orgs/FreeSynergy-Net/repos?per_page=100&type=all",
        ])
        .output()
        .map_err(|e| format!("gh: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "gh api failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let pages: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("the org listing is not JSON: {e}"))?;
    let mut repos = Vec::new();
    for page in pages.as_array().ok_or("the org listing has no pages")? {
        for repo in page
            .as_array()
            .ok_or("a page of the org listing is not a list")?
        {
            let slug = repo
                .get("full_name")
                .and_then(serde_json::Value::as_str)
                .ok_or("a listed repo has no full_name")?;
            let archived = repo
                .get("archived")
                .and_then(serde_json::Value::as_bool)
                .ok_or("a listed repo has no archived flag")?;
            repos.push((slug.to_string(), archived));
        }
    }
    if repos.is_empty() {
        return Err("the org listing is empty".into());
    }
    Ok(repos)
}
