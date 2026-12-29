//! Pattern: Specification (the former names of renamed repos, `data/former-repo-names.toml`: the attestation of a release made before a rename names
//! the OLD slug, and it is accepted only while the numeric repo id of this file equals the live id of the repo, so a re-created old name, which
//! has another id, never passes). Changed only with the rows of two advisors (`changed_by` names them).

use std::collections::BTreeSet;

use toml::Value;

use crate::data_lists::signer_repo;

/// One renamed repo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormerRepo {
    /// The current slug (`FreeSynergy-Net/<name>`).
    pub slug: String,
    /// The slugs the repo carried before, newest last (each `FreeSynergy-Net/<name>`).
    pub former: Vec<String>,
    /// The numeric repo id: a rename never changes it, a re-created old name has another one.
    pub id: u64,
    /// The date of the rename (`YYYY-MM-DD`), for the reader of the file.
    pub renamed: String,
}

/// The whole file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormerNames {
    /// The numeric id of the org that owns every listed repo (the certificate of a former name must name it).
    pub org_id: u64,
    /// The renamed repos.
    pub repos: Vec<FormerRepo>,
}

impl FormerNames {
    /// The former slugs of the repo `slug` (empty when it was never renamed).
    ///
    /// # Errors
    /// The file names the repo with another numeric id than the live one: no former name is trusted then.
    pub fn former_of(&self, slug: &str, live_id: u64) -> Result<Vec<String>, String> {
        match self.repos.iter().find(|r| r.slug == slug) {
            None => Ok(Vec::new()),
            Some(r) if r.id == live_id => Ok(r.former.clone()),
            Some(r) => Err(format!(
                "former-repo-names.toml gives {slug} the id {}, the live id is {live_id}",
                r.id
            )),
        }
    }
}

fn number(value: &Value, key: &str) -> Result<u64, String> {
    value
        .get(key)
        .and_then(Value::as_integer)
        .and_then(|n| u64::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("`{key}` must be a positive whole number"))
}

fn text(value: &Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("an entry has no {key}"))
}

fn repo_entry(entry: &Value, seen: &mut BTreeSet<String>) -> Result<FormerRepo, String> {
    let slug = text(entry, "slug")?;
    let former = entry
        .get("former")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| format!("{slug} has no `former` list"))?
        .iter()
        .map(|f| {
            f.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("a former name of {slug} is not text"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    for name in std::iter::once(&slug).chain(former.iter()) {
        if !signer_repo(name) {
            return Err(format!("{name:?} is not a repo of our org"));
        }
        if !seen.insert(name.clone()) {
            return Err(format!("{name} stands twice in the file"));
        }
    }
    Ok(FormerRepo {
        id: number(entry, "id")?,
        renamed: text(entry, "renamed")?,
        slug,
        former,
    })
}

/// `data/former-repo-names.toml`: `org_id` and `[[repo]]` with `slug`, `former` (a list), `id` and `renamed`; every name belongs to our org and stands
/// once in the whole file.
///
/// # Errors
/// The file is not valid, has no `changed_by` or `org_id`, an entry lacks a field, a name is outside our org, or a name stands twice.
pub fn parse_former_names(text_of_file: &str) -> Result<FormerNames, String> {
    let file: Value = text_of_file
        .parse()
        .map_err(|e| format!("not valid TOML: {e}"))?;
    if file
        .get("changed_by")
        .and_then(Value::as_str)
        .is_none_or(|c| c.trim().is_empty())
    {
        return Err("the file must name `changed_by` (the rows of two advisors)".into());
    }
    let mut seen = BTreeSet::new();
    let repos = file
        .get("repo")
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .map(|e| repo_entry(e, &mut seen))
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?
        .unwrap_or_default();
    Ok(FormerNames {
        org_id: number(&file, "org_id")?,
        repos,
    })
}
