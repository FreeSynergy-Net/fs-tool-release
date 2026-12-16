//! Pattern: Adapter + Null Object (the vault part of a module's `commands.toml`, cut vault-door-V0 D3 and V0-c: `[vault] runs_with` travels through the ONE emitter of `commands.toml` into `catalog/commands.json`, and a spec text of a vault access is parsed ONCE into an `AccessKind` of fs-interfaces, never compared as a string later).
//!
//! There is no second reader and no second parser: the table is a known field of the `commands.toml` table (`module_commands_fields`), it reaches the JSON with the rest of the document, and the spec text goes through `AccessKinds::parse_spec` of fs-interfaces (`person-field`, `runner`). What this file adds is the typed edge: the words of `runs_with` are `EntryKind`s (a bad word is a build error, never a surprise at run time), and a spec that names an unknown kind, a bad name or a package that is not the module of the catalog becomes `AccessKind::none()` (fail closed, section 7a.7, no panic). The vault itself still resolves the spec against its own read of the installed catalog (review VA-M5); this edge only reads the declaration.

use fs_kernel_interfaces::vault::{AccessKind, AccessKinds, EntryKind, VaultReason, VaultSettings};
use fs_types::CheckedName;
use serde_json::Value as Json;
use std::fmt;
use toml::{Table, Value};

/// The key of the vault table in `commands.toml` and in `catalog/commands.json`.
const KEY: &str = "vault";
/// The one word the vault table knows.
const RUNS_WITH: &str = "runs_with";
/// The key of a runner access (the only kind that has `runs_with`).
const RUNNER: &str = "runner";

/// Pattern: Value Object (a refusal of the vault part, with named variants and their facts; the build side and the read side of the catalog say the same words).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultProblem {
    /// The catalog text is no JSON.
    NotJson,
    /// `vault` is not a table.
    NotATable,
    /// A key other than `runs_with` stands in the vault table.
    UnknownKey { key: String },
    /// `runs_with` is not a list.
    NotAnArray,
    /// An entry of `runs_with` is not a word (it stands at `index`).
    NotAWord { index: usize },
    /// A word of `runs_with` is no entry kind.
    NotAnEntryKind { word: String },
    /// A word stands twice in `runs_with`.
    Doubled { word: String },
    /// A spec names a kind that is not registered.
    UnknownAccessKind { kind: String },
    /// A spec names a kind whose names are not of its form (or a part that does not fit).
    BadAccessName {
        kind: String,
        package: String,
        part: String,
    },
}

impl fmt::Display for VaultProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotJson => write!(f, "vault: the catalog is no JSON"),
            Self::NotATable => write!(f, "vault: is no table"),
            Self::UnknownKey { key } => write!(f, "vault: unknown field `{key}`"),
            Self::NotAnArray => write!(f, "vault: `{RUNS_WITH}` is no list"),
            Self::NotAWord { index } => {
                write!(f, "vault: entry {index} of `{RUNS_WITH}` is no word")
            }
            Self::NotAnEntryKind { word } => {
                write!(
                    f,
                    "vault: `{RUNS_WITH}` names `{word}`, which is no entry kind"
                )
            }
            Self::Doubled { word } => write!(f, "vault: `{RUNS_WITH}` names `{word}` twice"),
            Self::UnknownAccessKind { kind } => {
                write!(f, "vault: the access kind `{kind}` is not registered")
            }
            Self::BadAccessName {
                kind,
                package,
                part,
            } => write!(
                f,
                "vault: the names `{package}` / `{part}` do not fit the access kind `{kind}`"
            ),
        }
    }
}

impl std::error::Error for VaultProblem {}

/// The entry kinds a vault table says. Strict (K1): a table that is none, a key other than `runs_with`, a `runs_with` that is no list, an entry that is no word, a word that is no entry kind or stands twice are each a problem, never dropped.
fn entry_kinds(vault: &Json) -> Result<Vec<EntryKind>, VaultProblem> {
    let table = vault.as_object().ok_or(VaultProblem::NotATable)?;
    if let Some(key) = table.keys().find(|k| k.as_str() != RUNS_WITH) {
        return Err(VaultProblem::UnknownKey { key: key.clone() });
    }
    let Some(list) = table.get(RUNS_WITH) else {
        return Ok(Vec::new());
    };
    let items = list.as_array().ok_or(VaultProblem::NotAnArray)?;
    let mut seen: Vec<EntryKind> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let word = item.as_str().ok_or(VaultProblem::NotAWord { index })?;
        let kind = EntryKind::parse(word).map_err(|_| VaultProblem::NotAnEntryKind {
            word: word.to_owned(),
        })?;
        if seen.contains(&kind) {
            return Err(VaultProblem::Doubled {
                word: word.to_owned(),
            });
        }
        seen.push(kind);
    }
    Ok(seen)
}

/// The entry kinds the `[vault]` table of a source says; empty when it has no such table.
///
/// # Errors
/// A [`VaultProblem`] for anything the table says wrongly.
pub(crate) fn declared(doc: &Table) -> Result<Vec<EntryKind>, VaultProblem> {
    match doc.get(KEY) {
        None => Ok(Vec::new()),
        Some(v @ Value::Table(_)) => {
            let json = serde_json::to_value(v).map_err(|_| VaultProblem::NotATable)?;
            entry_kinds(&json)
        }
        Some(_) => Err(VaultProblem::NotATable),
    }
}

/// [`declared`] for the text of a `commands.toml` (the build side as a library call).
///
/// # Errors
/// A [`VaultProblem`]; a text that is no TOML is [`VaultProblem::NotATable`] here, the emit says the TOML error itself.
pub fn declared_in(source: &str) -> Result<Vec<EntryKind>, VaultProblem> {
    let doc: Table = toml::from_str(source).map_err(|_| VaultProblem::NotATable)?;
    declared(&doc)
}

/// The entry kinds the INSTALLED `catalog/commands.json` of a module lets it run with (read side, as strict as the build side).
///
/// # Errors
/// A [`VaultProblem`] when the JSON is no JSON or its vault part is wrong.
pub fn runs_with(catalog: &str) -> Result<Vec<EntryKind>, VaultProblem> {
    let json: Json = serde_json::from_str(catalog).map_err(|_| VaultProblem::NotJson)?;
    json.get(KEY).map_or(Ok(Vec::new()), entry_kinds)
}

/// BUILD side: a spec text parsed ONCE into its kind. An unknown kind or a name not of its form is a build error, never a silent none.
///
/// # Errors
/// [`VaultProblem::UnknownAccessKind`] or [`VaultProblem::BadAccessName`].
pub fn build_access(kind: &str, package: &str, part: &str) -> Result<AccessKind, VaultProblem> {
    AccessKinds::standard(VaultSettings::standard())
        .parse_spec(kind, package, part)
        .map_err(|denied| match denied.reason() {
            VaultReason::BadInput => VaultProblem::BadAccessName {
                kind: kind.to_owned(),
                package: package.to_owned(),
                part: part.to_owned(),
            },
            _ => VaultProblem::UnknownAccessKind {
                kind: kind.to_owned(),
            },
        })
}

/// READ side: a spec text parsed once. Any refusal is no access (`AccessKind::none()`, fail closed, never a panic): the installed catalog and the spec of a peer are not the place to stop a build.
#[must_use]
pub fn parse_access(kind: &str, package: &str, part: &str) -> AccessKind {
    build_access(kind, package, part).unwrap_or_else(|_| AccessKind::none())
}

/// [`parse_access`] for a spec about the module of `catalog` (its installed `commands.json`): a runner is resolved with the `runs_with` of THIS catalog and only when it names this module (a runner of another module, or a catalog that cannot be read, is no access). The spec never says its own `runs_with` (review VA-M5).
#[must_use]
pub fn access_in_catalog(catalog: &str, kind: &str, package: &str, part: &str) -> AccessKind {
    let access = parse_access(kind, package, part);
    if access.key() != RUNNER {
        return access;
    }
    let module = serde_json::from_str::<Json>(catalog)
        .ok()
        .and_then(|j| j["module"].as_str().map(str::to_owned));
    match (module, runs_with(catalog)) {
        (Some(m), Ok(kinds)) if access.package().is_some_and(|p| p.as_str() == m) => {
            access.resolved(kinds)
        }
        _ => AccessKind::none(),
    }
}
