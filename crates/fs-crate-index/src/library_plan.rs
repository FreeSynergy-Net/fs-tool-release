//! Pattern: Facade over `cargo metadata` - what a library release packages and which of it waits for the human approval.
//!
//! Publishable = `publish` is not `false` (an empty list = false). The security list is DATA (`data/security-listed-crates.toml`), never code. A repo without a tracked
//! `Cargo.lock` is refused: `cargo package --locked` needs it and every `.crate` must come from the tag's own lock (CUT-release-lines 17.3 2a).

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};

/// Arguments of the subcommand `library-plan`.
#[derive(clap::Args, Clone)]
pub struct LibraryPlanArgs {
    /// Workspace of the checkout (the tag commit).
    #[arg(long, default_value = ".")]
    pub workspace: PathBuf,
    /// The security list (data file).
    #[arg(long)]
    pub listed: PathBuf,
    /// Optional crate names (comma separated) to release; each MUST be a publishable crate of the tag (else RED). Empty = every publishable crate.
    #[arg(long, value_delimiter = ',')]
    pub only: Vec<String>,
}

/// The security list: names and prefixes.
#[derive(Debug)]
pub struct Listed {
    prefixes: Vec<String>,
    names: Vec<String>,
}

impl Listed {
    /// # Errors
    /// The text is not the expected TOML.
    pub fn parse(text: &str) -> Result<Self> {
        let t: toml::Table = text.parse().context("security list is not TOML")?;
        let list = |k: &str| -> Result<Vec<String>> {
            t.get(k)
                .and_then(toml::Value::as_array)
                .with_context(|| format!("security list: `{k}` missing"))?
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .context("security list: not a string")
                })
                .collect()
        };
        Ok(Self {
            prefixes: list("prefixes")?,
            names: list("names")?,
        })
    }

    /// True when the crate waits for the approval.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name) || self.prefixes.iter().any(|p| name.starts_with(p))
    }
}

/// One publishable crate of the workspace.
#[derive(Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub version: String,
    pub listed: bool,
}

/// The publishable crates of a `cargo metadata` document, in name order.
///
/// # Errors
/// The document has no `packages`.
pub fn members(meta: &Value, listed: &Listed) -> Result<Vec<Member>> {
    let pkgs = meta
        .get("packages")
        .and_then(Value::as_array)
        .context("cargo metadata: no packages")?;
    let ids: Vec<&str> = meta
        .get("workspace_members")
        .and_then(Value::as_array)
        .context("cargo metadata: no workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut out: Vec<Member> = pkgs
        .iter()
        .filter(|p| p["id"].as_str().is_some_and(|i| ids.contains(&i)))
        .filter(|p| p["publish"].as_array().is_none_or(|r| !r.is_empty()))
        .filter_map(|p| {
            let name = p["name"].as_str()?.to_owned();
            Some(Member {
                version: p["version"].as_str()?.to_owned(),
                listed: listed.contains(&name),
                name,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// Names of the workspace members that are NOT publishable (`publish = false`): `cargo package --workspace` would package them too, so they are passed as `--exclude`.
///
/// # Errors
/// The document has no `packages`.
pub fn excluded(meta: &Value) -> Result<Vec<String>> {
    let all = members(
        meta,
        &Listed {
            prefixes: vec![],
            names: vec![],
        },
    )?;
    let ids: Vec<&str> = meta["workspace_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut out: Vec<String> = meta["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["id"].as_str().is_some_and(|i| ids.contains(&i)))
        .filter_map(|p| p["name"].as_str())
        .filter(|n| !all.iter().any(|m| m.name == *n))
        .map(str::to_owned)
        .collect();
    out.sort();
    Ok(out)
}

/// The plan of a library release as JSON: `{"crates":[{name,version,listed}],"excluded":[name]}`.
///
/// # Errors
/// No tracked `Cargo.lock`, `cargo metadata` fails, the list is unreadable, or nothing is publishable.
pub fn plan(a: &LibraryPlanArgs) -> Result<Value> {
    ensure!(
        lock_tracked_strict(&a.workspace)?,
        "RED: no tracked Cargo.lock at the tag commit: the library release runs `cargo package --locked` and every .crate must come from the tag's own lock; commit the Cargo.lock in the next push (CUT-release-lines 17.3 2a)"
    );
    let listed = Listed::parse(&std::fs::read_to_string(&a.listed).context("security list")?)?;
    let o = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1", "--locked"])
        .current_dir(&a.workspace)
        .output()
        .context("cargo metadata")?;
    ensure!(
        o.status.success(),
        "cargo metadata: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    let meta: Value = serde_json::from_slice(&o.stdout)?;
    let mut m = members(&meta, &listed)?;
    let mut skipped = excluded(&meta)?;
    for name in a.only.iter().filter(|n| !n.is_empty()) {
        ensure!(
            m.iter().any(|c| &c.name == name),
            "RED: `{name}` is not a publishable crate of this tag (publish = false or not a workspace member): a crate name is checked against cargo metadata, never trusted"
        );
    }
    if a.only.iter().any(|n| !n.is_empty()) {
        let (keep, drop): (Vec<_>, Vec<_>) = m.into_iter().partition(|c| a.only.contains(&c.name));
        skipped.extend(drop.into_iter().map(|c| c.name));
        skipped.sort();
        m = keep;
    }
    if m.is_empty() {
        bail!(
            "no publishable crate in {} (every package has publish = false)",
            a.workspace.display()
        );
    }
    Ok(json!({
        "crates": m.iter().map(|c| json!({"name": c.name, "version": c.version, "listed": c.listed})).collect::<Vec<_>>(),
        "excluded": skipped,
    }))
}

/// `Cargo.lock` is tracked: `git ls-files --error-unmatch` (a git failure is "not tracked": here the safe side is to refuse).
fn lock_tracked_strict(dir: &Path) -> Result<bool> {
    Ok(Command::new("git")
        .args(["ls-files", "--error-unmatch", "Cargo.lock"])
        .current_dir(dir)
        .output()
        .context("git")?
        .status
        .success())
}
