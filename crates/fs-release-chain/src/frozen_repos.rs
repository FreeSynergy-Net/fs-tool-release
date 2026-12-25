//! Pattern: Specification – decides from the changed files of one head whether a frozen module repo may land it (no I/O; the step feeds it).
//!
//! The list of frozen repos is DATA (`data/frozen-repos.toml`, read from this build, never from the repo being landed, so a repo
//! cannot unfreeze itself). A frozen repo takes no pin (a dependency, `[patch]` or `Cargo.lock` change), no rename (a package
//! name) and no value switch (`value_switches = ["file:key"]`); bug fixes, security fixes, kit rows, docs and the conversion
//! itself land. Where a file cannot be read the answer is no (fail closed), never "nothing found".

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

use crate::frozen_conversion::{is_registry_only, lock_only_shrinks, RegistryIndex};
use crate::frozen_registry_switch::{is_registry_switch, shipped as shipped_switch};
use crate::frozen_switch::{changed_lines, names_key};

/// The list as shipped with this build.
pub const SHIPPED: &str = include_str!("../data/frozen-repos.toml");

/// One frozen repo.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FrozenRepo {
    pub name: String,
    pub class: String,
    pub since: String,
    /// `file:key` pairs whose change is a value switch.
    #[serde(default)]
    pub value_switches: Vec<String>,
}

/// The whole list.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FrozenRepos {
    #[serde(default)]
    pub repo: Vec<FrozenRepo>,
}

impl FrozenRepos {
    /// Parses a list.
    ///
    /// # Errors
    /// The text of the TOML error.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("frozen-repos.toml: {e}"))
    }

    /// The list of this build.
    ///
    /// # Errors
    /// Never in a sound build; the text of the parse error otherwise.
    pub fn shipped() -> Result<Self, String> {
        Self::parse(SHIPPED)
    }

    /// The entry of the repo `name` (`fs-module-movie`), if it is frozen.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&FrozenRepo> {
        self.repo.iter().find(|r| r.name.eq_ignore_ascii_case(name))
    }
}

/// One changed file: its path, its content before (`None`: added) and after (`None`: deleted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

/// Why a frozen repo refuses a head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// A dependency, `[patch]` or `Cargo.lock` change.
    Pin(String),
    /// A package name changed.
    Rename(String),
    /// A listed `file:key` changed.
    ValueSwitch(String),
    /// A file could not be read or parsed: no answer is a no.
    Unreadable(String),
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pin(p) => write!(f, "a pin ({p})"),
            Self::Rename(p) => write!(f, "a rename ({p})"),
            Self::ValueSwitch(p) => write!(f, "a value switch ({p})"),
            Self::Unreadable(p) => write!(f, "{p} cannot be read (fail closed)"),
        }
    }
}

const DEP_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// Every dependency-like table of a manifest, flattened to `path -> value`.
fn dep_rows(doc: &toml::Table) -> BTreeMap<String, toml::Value> {
    let mut rows = BTreeMap::new();
    let mut add = |prefix: &str, t: Option<&toml::Value>| {
        if let Some(toml::Value::Table(t)) = t {
            for (k, v) in t {
                rows.insert(format!("{prefix}{k}"), v.clone());
            }
        }
    };
    for name in DEP_TABLES {
        add(&format!("{name}."), doc.get(name));
    }
    let ws = doc.get("workspace");
    add(
        "workspace.dependencies.",
        ws.and_then(|w| w.get("dependencies")),
    );
    add("patch.", doc.get("patch"));
    add("replace.", doc.get("replace"));
    if let Some(toml::Value::Table(targets)) = doc.get("target") {
        for (cfg, t) in targets {
            for name in DEP_TABLES {
                add(&format!("target.{cfg}.{name}."), t.get(name));
            }
        }
    }
    rows
}

fn package_name(doc: &toml::Table) -> Option<&str> {
    doc.get("package")?.get("name")?.as_str()
}

/// Every name a manifest gives out: the package, the library and each binary.
fn names(doc: &toml::Table) -> Vec<String> {
    let mut out: Vec<String> = package_name(doc).map(str::to_string).into_iter().collect();
    if let Some(n) = doc
        .get("lib")
        .and_then(|l| l.get("name"))
        .and_then(toml::Value::as_str)
    {
        out.push(format!("lib:{n}"));
    }
    if let Some(toml::Value::Array(bins)) = doc.get("bin") {
        out.extend(
            bins.iter()
                .filter_map(|b| b.get("name")?.as_str())
                .map(|n| format!("bin:{n}")),
        );
    }
    out.sort();
    out
}

fn is_manifest(path: &str) -> bool {
    path == "Cargo.toml" || path.ends_with("/Cargo.toml")
}

fn is_lock(path: &str) -> bool {
    path == "Cargo.lock" || path.ends_with("/Cargo.lock")
}

/// A file that pins the build without being a manifest: the cargo config (`[patch]`, `[source]` replace) and the toolchain file.
fn is_build_pin(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let in_cargo_dir = path.rsplit('/').nth(1) == Some(".cargo");
    (in_cargo_dir && (name == "config" || name == "config.toml"))
        || name == "rust-toolchain"
        || name == "rust-toolchain.toml"
}

/// What the head itself holds, read from its tree (not from the diff): a sheet kept or added still counts for the conversion shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    /// `commands.toml` and `metainfo.xml` are both present at the head root (added or kept).
    pub sheet: bool,
    /// At least one `Cargo.toml` is still in the head tree (a native crate stays).
    pub manifest_left: bool,
    /// At least one `Cargo.lock` is still in the head tree.
    pub lock_left: bool,
}

/// The conversion shape: the sheet is at the head root and at least one crate manifest is deleted. Deleted files are excused; a kept
/// manifest or a changed lock is judged on its own (a native crate that stays may not be pinned or renamed).
fn is_conversion(changes: &[FileChange], head: Head) -> bool {
    head.sheet
        && changes
            .iter()
            .any(|c| is_manifest(&c.path) && c.new.is_none())
}

/// The reasons a frozen repo refuses this head (empty: it may land). A conversion head is judged by what it keeps: the deleted
/// manifests and locks are the conversion; a pin or rename in a file that stays is still a no.
#[must_use]
pub fn refusals(entry: &FrozenRepo, changes: &[FileChange], head: Head) -> Vec<Reason> {
    refusals_indexed(entry, changes, head, None)
}

/// Like [`refusals`], with the registry index at hand: a conversion head whose new manifests and lock stay inside the registry
/// (`frozen_conversion`) is not a pin. Without an index (`None`) nothing of that is excused.
#[must_use]
pub fn refusals_indexed(
    entry: &FrozenRepo,
    changes: &[FileChange],
    head: Head,
    index: Option<&dyn RegistryIndex>,
) -> Vec<Reason> {
    let conversion = is_conversion(changes, head);
    let mut out = Vec::new();
    let inside = match (conversion, index) {
        (true, Some(index)) => match is_registry_only(changes, index) {
            Ok(inside) => inside,
            Err(why) => {
                out.push(Reason::Unreadable(why));
                false
            }
        },
        _ => false,
    };
    // the named shape `registry-switch`: exactly the address change of our crate repository (None: the data cannot be read, nothing is excused)
    let switch = shipped_switch().ok();
    for c in changes {
        let gone = c.new.is_none();
        if is_lock(&c.path) && conversion {
            // gone: excused when no manifest is left to resolve against; changed: excused when it shrinks or stays inside the registry.
            let excused = match (&c.old, &c.new) {
                (_, None) => !head.manifest_left,
                (Some(old), Some(new)) => {
                    let Some(ok) = lock_only_shrinks(old, new) else {
                        out.push(Reason::Unreadable(c.path.clone()));
                        continue;
                    };
                    ok || inside
                }
                (None, Some(_)) => inside,
            };
            if !excused {
                out.push(Reason::Pin(c.path.clone()));
            }
            continue;
        }
        // Deleting a cargo config or toolchain file is free when the RESULT tree has no manifest and no lock at all (nothing is left that the
        // file could pin); an added or changed one stays a pin (Advisor2, tree not diff).
        if is_build_pin(&c.path) && gone && !head.manifest_left && !head.lock_left {
            continue;
        }
        if is_lock(&c.path) || is_build_pin(&c.path) {
            if switch.as_ref().is_some_and(|s| is_registry_switch(c, s)) {
                continue;
            }
            if !(conversion && gone) {
                out.push(Reason::Pin(c.path.clone()));
            }
            continue;
        }
        if is_manifest(&c.path) && !(conversion && gone) {
            let parse = |t: &Option<String>| {
                t.as_deref()
                    .map_or(Ok(toml::Table::new()), str::parse::<toml::Table>)
            };
            let (Ok(old), Ok(new)) = (parse(&c.old), parse(&c.new)) else {
                out.push(Reason::Unreadable(c.path.clone()));
                continue;
            };
            if dep_rows(&old) != dep_rows(&new) && !inside {
                out.push(Reason::Pin(c.path.clone()));
            }
            if c.old.is_some() && names(&old) != names(&new) {
                out.push(Reason::Rename(c.path.clone()));
            }
        }
        for switch in &entry.value_switches {
            let Some((file, key)) = switch.split_once(':') else {
                out.push(Reason::Unreadable(format!("value switch {switch}")));
                continue;
            };
            if c.path == file {
                let (old, new) = (
                    c.old.as_deref().unwrap_or(""),
                    c.new.as_deref().unwrap_or(""),
                );
                if changed_lines(old, new).iter().any(|l| names_key(l, key)) {
                    out.push(Reason::ValueSwitch(switch.clone()));
                }
            }
        }
    }
    out
}
