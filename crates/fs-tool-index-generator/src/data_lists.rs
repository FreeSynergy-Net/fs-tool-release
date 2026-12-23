//! Pattern: Adapter (the small data lists of the generator: accepted release workflows, pinned owners, owner transfers, skips; each file names
//! `changed_by` (the rows of two advisors, a check and not the floor) and is read from `origin/main` only; a file that does not parse is an error,
//! never an empty list).

use std::collections::BTreeSet;

use toml::Value;

use crate::release::{ListedVersion, Transfer};

/// A tool release (tag and the sha it points to) whose `release.yml` may sign `.crate` attestations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptedWorkflow {
    /// The tool release tag.
    pub tag: String,
    /// The 40-hex sha of the commit it points to (the accepted signer ref).
    pub sha: String,
}

/// A name that only one repo may carry (security-listed names).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedOwner {
    /// Crate name.
    pub name: String,
    /// The repo (`Owner/name`) that carries it.
    pub repo: String,
}

fn load(text: &str, key: &str) -> Result<Vec<Value>, String> {
    let value: Value = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    if value
        .get("changed_by")
        .and_then(Value::as_str)
        .is_none_or(|c| c.trim().is_empty())
    {
        return Err("the file must name `changed_by` (the rows of two advisors)".into());
    }
    Ok(value
        .get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

fn field(entry: &Value, k: &str) -> Result<String, String> {
    entry
        .get(k)
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .ok_or(format!("an entry has no {k}"))
}

/// `data/accepted-release-workflows.toml`: `[[workflow]]` with `tag` and a 40-hex `sha`; a sha stands once.
///
/// # Errors
/// The file is not valid, has no `changed_by`, an entry lacks a field or has a sha that is not 40 hex digits, or a sha stands twice.
pub fn parse_accepted_workflows(text: &str) -> Result<Vec<AcceptedWorkflow>, String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for entry in load(text, "workflow")? {
        let (tag, sha) = (
            field(&entry, "tag")?,
            field(&entry, "sha")?.to_ascii_lowercase(),
        );
        if sha.len() != 40 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("{tag}: the sha must be 40 hex digits"));
        }
        if !seen.insert(sha.clone()) {
            return Err(format!("{tag}: the sha is listed twice"));
        }
        out.push(AcceptedWorkflow { tag, sha });
    }
    Ok(out)
}

/// `data/crate-owners-pinned.toml`: `[[pin]]` with `name` and `repo`; a name stands once.
///
/// # Errors
/// The file is not valid, has no `changed_by`, an entry lacks a field, or a name is pinned twice.
pub fn parse_pinned_owners(text: &str) -> Result<Vec<PinnedOwner>, String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for entry in load(text, "pin")? {
        let pin = PinnedOwner {
            name: field(&entry, "name")?,
            repo: field(&entry, "repo")?,
        };
        if !seen.insert(pin.name.clone()) {
            return Err(format!("{}: pinned twice", pin.name));
        }
        out.push(pin);
    }
    Ok(out)
}

/// `data/crate-owner-transfers.toml`: `[[transfer]]` with `name`, `from`, `to`, `from_version`.
///
/// # Errors
/// The file is not valid, has no `changed_by`, or an entry lacks a field.
pub fn parse_transfers(text: &str) -> Result<Vec<Transfer>, String> {
    load(text, "transfer")?
        .iter()
        .map(|e| {
            Ok(Transfer {
                name: field(e, "name")?,
                from: field(e, "from")?,
                to: field(e, "to")?,
                from_version: field(e, "from_version")?,
            })
        })
        .collect()
}

/// `data/crate-skip.toml`: `[[skip]]` with `name`, `version`, `reason`.
///
/// # Errors
/// The file is not valid, has no `changed_by`, or an entry lacks a field.
pub fn parse_skips(text: &str) -> Result<Vec<ListedVersion>, String> {
    load(text, "skip")?
        .iter()
        .map(|e| {
            Ok(ListedVersion {
                name: field(e, "name")?,
                version: field(e, "version")?,
                reason: field(e, "reason")?,
            })
        })
        .collect()
}

/// `data/allowed-registries.toml`: `[[registry]]` with `url`: the foreign registries (besides crates.io) a NEW row may name.
///
/// # Errors
/// The file is not valid, has no `changed_by`, or an entry has no url.
pub fn parse_allowed_registries(text: &str) -> Result<Vec<String>, String> {
    load(text, "registry")?
        .iter()
        .map(|e| field(e, "url"))
        .collect()
}

/// The addresses of OUR indexes: `data/registry-address.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryAddresses {
    /// The generated index (`[[registry]]`), served over https.
    pub address: String,
    /// The old git index (`[[old-registry]]`), ours until it is deleted.
    pub old_index: String,
}

impl RegistryAddresses {
    /// The registries that count as OURS for a dependency: the old index and the sparse form of the new one (a dependency that names one of
    /// them is written without a `registry`).
    #[must_use]
    pub fn own_registries(&self) -> Vec<String> {
        vec![
            self.old_index.clone(),
            format!("sparse+{}/", self.address.trim_end_matches('/')),
        ]
    }
}

fn exactly_one(text: &str, table: &str) -> Result<String, String> {
    let mut urls = load(text, table)?
        .iter()
        .map(|e| field(e, "url"))
        .collect::<Result<Vec<_>, _>>()?;
    match (urls.pop(), urls.is_empty()) {
        (Some(url), true) => Ok(url),
        _ => Err(format!(
            "registry-address.toml must hold exactly one [[{table}]]"
        )),
    }
}

/// `data/registry-address.toml`: exactly one `[[registry]]` and exactly one `[[old-registry]]`, each with `url` (the ONE place of both).
///
/// # Errors
/// The file is not valid, has no `changed_by`, a table is missing or repeated, or an entry has no url.
pub fn parse_registry_address(text: &str) -> Result<RegistryAddresses, String> {
    Ok(RegistryAddresses {
        address: exactly_one(text, "registry")?,
        old_index: exactly_one(text, "old-registry")?,
    })
}
