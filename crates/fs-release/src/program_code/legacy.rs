//! Pattern: Specification (the list of the old stock and the ratchet over it: an entry may only shrink or vanish, never grow, move later or appear; the Memento is the list of `origin/main`).

use std::fs;
use std::path::Path;

use fs_gate::ratchet::{Loosening, Ratchet};
use serde::Deserialize;

/// The list shipped with this revision of fs-release (never taken from the caller).
pub const EMBEDDED: &str = include_str!("../../../../data/program-code-legacy.toml");

/// A program with old code that is allowed to shrink; it is replaced (`replaced_by`), not ended by a date.
#[derive(Clone, Debug, Deserialize)]
pub struct Legacy {
    pub repo: String,
    pub repository_id: u64,
    pub max_files: u64,
    pub max_lines: u64,
    #[serde(default)]
    pub replaced_by: Vec<String>,
    #[serde(default)]
    pub card: String,
}

/// A repo with an old name that is a library, not a program (exempt from the name signal only).
#[derive(Clone, Debug, Deserialize)]
pub struct Library {
    pub repo: String,
    #[serde(default)]
    pub repository_id: u64,
}

/// The whole list file.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct List {
    #[serde(default)]
    pub prefixes: Vec<String>,
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub legacy: Vec<Legacy>,
    #[serde(default)]
    pub library: Vec<Library>,
}

impl List {
    /// Parses a list text.
    ///
    /// # Errors
    /// The text is not valid TOML of the list.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// The embedded list, or the file when given.
    ///
    /// # Errors
    /// The file cannot be read or parsed.
    pub fn load(file: Option<&Path>) -> Result<Self, String> {
        match file {
            None => Self::parse(EMBEDDED),
            Some(p) => {
                Self::parse(&fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?)
            }
        }
    }

    /// The entry of this repository id (0 means "no repository found" and never matches).
    #[must_use]
    pub fn legacy_of(&self, id: u64) -> Option<&Legacy> {
        (id != 0)
            .then(|| self.legacy.iter().find(|l| l.repository_id == id))
            .flatten()
    }

    /// True when the repo is listed as a library (by id when the entry has one, else by name).
    #[must_use]
    pub fn is_library(&self, id: u64, repo: &str) -> bool {
        let name = repo.rsplit('/').next().unwrap_or(repo);
        self.library.iter().any(|l| {
            if l.repository_id != 0 {
                l.repository_id == id
            } else {
                l.repo.rsplit('/').next().unwrap_or(&l.repo) == name
            }
        })
    }
}

/// The ratchet: every line says why `new` is looser than `base`. A listed program may only get smaller (files, lines) or leave the list;
/// no new entry (the old stock is closed), no new library, no new prefix or name (each would let a program out of the rule).
#[must_use]
pub fn ratchet(base: &List, new: &List) -> Vec<String> {
    let mut out = Vec::new();
    for n in &new.legacy {
        let Some(b) = find_base(base, n) else {
            out.push(format!(
                "{}: new legacy entry (the old stock is closed)",
                n.repo
            ));
            continue;
        };
        if n.max_files > b.max_files {
            out.push(format!(
                "{}: max_files {} is higher than {}",
                n.repo, n.max_files, b.max_files
            ));
        }
        if n.max_lines > b.max_lines {
            out.push(format!(
                "{}: max_lines {} is higher than {}",
                n.repo, n.max_lines, b.max_lines
            ));
        }
    }
    for l in &new.library {
        match base.library.iter().find(|b| b.repo == l.repo) {
            None => out.push(format!("{}: new library entry", l.repo)),
            Some(b) if b.repository_id != l.repository_id => out.push(format!(
                "{}: library repository_id {} differs from {}",
                l.repo, l.repository_id, b.repository_id
            )),
            Some(_) => {}
        }
    }
    for (what, n, b) in [
        ("prefix", &new.prefixes, &base.prefixes),
        ("name", &new.names, &base.names),
    ] {
        for x in n.iter().filter(|x| !b.contains(x)) {
            out.push(format!(
                "{x}: new {what} (it would exempt repos from the rule)"
            ));
        }
    }
    out
}

/// The entry of `base` that `n` stands for: the same repository id, or (when one of the two has no id yet) the same repo name.
fn find_base<'a>(base: &'a List, n: &Legacy) -> Option<&'a Legacy> {
    base.legacy_of(n.repository_id).or_else(|| {
        base.legacy
            .iter()
            .find(|b| b.repo == n.repo && (b.repository_id == 0 || n.repository_id == 0))
    })
}

impl Ratchet for List {
    fn loosened_since(&self, base: &Self) -> Vec<Loosening> {
        ratchet(base, self).into_iter().map(Loosening).collect()
    }
}
