//! Pattern: Facade over `cargo metadata` - what a library release packages and which of it waits for the human approval.
//!
//! Publishable = `publish` is not `false` (an empty list = false). The security list is DATA (`data/security-list.toml`, fail closed), never code. A repo without a tracked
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
    /// The security list (`data/security-list.toml` of the tool at the workflow's own ref).
    #[arg(long)]
    pub listed: PathBuf,
    /// The repo the release runs in, name without owner (`GITHUB_REPOSITORY` after the slash); a repo rule of the list lists every crate of it.
    #[arg(long)]
    pub repo: String,
    /// The release tag (`v0.2.0`; a leading `v` is dropped). EVERY planned crate must have exactly this version (a version is immutable: one tag, one version).
    #[arg(long)]
    pub tag: String,
    /// Optional crate names (comma separated) to release; each MUST be a publishable crate of the tag (else RED). Empty = every publishable crate.
    #[arg(long, value_delimiter = ',')]
    pub only: Vec<String>,
}

/// The security list of the org (`data/security-list.toml`, section `approval`): prefixes, crate names and repos. Fails closed: a list that is unreadable,
/// not TOML or without any approval rule lists EVERY crate (every library release then waits for the human approval).
#[derive(Debug)]
pub struct Listed {
    prefixes: Vec<String>,
    names: Vec<String>,
    repos: Vec<String>,
    /// The fail-closed state: every crate is listed.
    all: bool,
    /// Why the list is fail-closed (for the log); `None` for a good list.
    reason: Option<String>,
    /// The repo the release runs in (name without owner, from `github.repository`, never an input); a repo rule lists every crate of it, whatever its name.
    repo: String,
}

impl Listed {
    /// Reads the list file; an unreadable file is the fail-closed list.
    #[must_use]
    pub fn load(path: &Path, repo: &str) -> Self {
        match std::fs::read_to_string(path) {
            Ok(t) => Self::parse(&t, repo),
            Err(e) => Self::closed(repo, format!("security list unreadable: {e}")),
        }
    }

    /// Parses the list text; broken TOML or no approval rule at all is the fail-closed list.
    #[must_use]
    pub fn parse(text: &str, repo: &str) -> Self {
        let t: toml::Table = match text.parse() {
            Ok(t) => t,
            Err(e) => return Self::closed(repo, format!("security list is not TOML: {e}")),
        };
        let names_of = |k: &str| -> Vec<String> {
            t.get("approval")
                .and_then(|a| a.get(k))
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|r| r.get("name").and_then(toml::Value::as_str))
                .map(str::to_owned)
                .collect()
        };
        let (prefixes, names, repos) = (names_of("prefix"), names_of("crate"), names_of("repo"));
        if prefixes.is_empty() && names.is_empty() && repos.is_empty() {
            return Self::closed(repo, "security list has no approval rule".into());
        }
        Self {
            prefixes,
            names,
            repos,
            all: false,
            reason: None,
            repo: repo.to_owned(),
        }
    }

    fn closed(repo: &str, reason: String) -> Self {
        Self {
            prefixes: vec![],
            names: vec![],
            repos: vec![],
            all: true,
            reason: Some(reason),
            repo: repo.to_owned(),
        }
    }

    /// A list that lists nothing (only to find which crates are publishable).
    fn none() -> Self {
        Self {
            prefixes: vec![],
            names: vec![],
            repos: vec![],
            all: false,
            reason: None,
            repo: String::new(),
        }
    }

    /// Why the list lists everything, if it does.
    #[must_use]
    pub fn closed_reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    /// True when the crate waits for the approval: listed prefix, listed crate, listed repo, or the fail-closed list.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.all
            || self.names.iter().any(|n| n == name)
            || self.prefixes.iter().any(|p| name.starts_with(p))
            || self.repos.contains(&self.repo)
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
    let all = members(meta, &Listed::none())?;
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
    let listed = Listed::load(&a.listed, &a.repo);
    if let Some(r) = listed.closed_reason() {
        eprintln!("::warning::{r}: every crate is treated as security-listed (fail closed)");
    }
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
    // the per-crate tag `<crate>-vX.Y.Z` names ONE crate: only that one is planned (a `--only` that names others is a mistake, RED)
    let form = fs_tool_allow_list::form_of_ref(&format!(
        "refs/tags/{}",
        if a.tag.starts_with('v') || a.tag.contains("-v") {
            a.tag.clone()
        } else {
            format!("v{}", a.tag)
        }
    ))?;
    let only: Vec<String> = match &form.krate {
        Some(k) => {
            ensure!(
                a.only.iter().all(|n| n.is_empty() || n == k),
                "RED: the tag `{}` releases only `{k}`, but `--only` names {}",
                a.tag,
                a.only.join(",")
            );
            vec![k.clone()]
        }
        None => a.only.clone(),
    };
    for name in only.iter().filter(|n| !n.is_empty()) {
        ensure!(
            m.iter().any(|c| &c.name == name),
            "RED: `{name}` is not a publishable crate of this tag (publish = false or not a workspace member): a crate name is checked against cargo metadata, never trusted"
        );
    }
    if only.iter().any(|n| !n.is_empty()) {
        let (keep, drop): (Vec<_>, Vec<_>) = m.into_iter().partition(|c| only.contains(&c.name));
        skipped.extend(drop.into_iter().map(|c| c.name));
        skipped.sort();
        m = keep;
    }
    let want = form.version.as_str();
    if let Some(bad) = m.iter().find(|c| c.version != want) {
        bail!(
            "RED: crate `{}` is at version {} but the tag is {}: a tag releases ONLY crates at the tag version (a version is immutable; an unchanged crate would get a second, different .crate); use `version.workspace = true`, `publish = false`, or leave the crate out with `crates:`",
            bad.name,
            bad.version,
            a.tag
        );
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
