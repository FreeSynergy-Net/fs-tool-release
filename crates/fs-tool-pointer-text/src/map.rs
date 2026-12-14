//! Pattern: Specification (reading the map `data/rename-stage2-map.toml`: the `[pointer]` table and the published rows).

use std::fs;
use std::path::Path;

/// The `[pointer]` table: everything a pointer text takes from data.
#[derive(Debug, Clone)]
pub struct PointerData {
    pub registry: String,
    pub edition: String,
    pub license: String,
    pub repository: String,
    pub members_dir: String,
}

/// One published row: the old crate (the pointer's name), the new crate it points to, the repo that owns the new crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub old: String,
    pub new: String,
    pub repo: String,
}

#[derive(Debug, Clone)]
pub struct Map {
    pub data: PointerData,
    pub pairs: Vec<Pair>,
}

impl Map {
    /// Read the map.
    ///
    /// # Errors
    /// The file is missing, not TOML, or lacks a key of `[pointer]`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Parse the map text.
    ///
    /// # Errors
    /// As [`Map::load`].
    pub fn parse(text: &str) -> Result<Self, String> {
        let t: toml::Table = text.parse().map_err(|e| format!("not TOML ({e})"))?;
        let p = t
            .get("pointer")
            .and_then(toml::Value::as_table)
            .ok_or("no [pointer] table")?;
        let key = |k: &str| -> Result<String, String> {
            p.get(k)
                .and_then(toml::Value::as_str)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
                .ok_or_else(|| format!("[pointer] has no `{k}`"))
        };
        let data = PointerData {
            registry: key("registry")?,
            edition: key("edition")?,
            license: key("license")?,
            repository: key("repository")?,
            members_dir: key("members_dir")?,
        };
        let mut pairs = Vec::new();
        for row in t
            .get("pair")
            .and_then(toml::Value::as_array)
            .map_or(&[][..], Vec::as_slice)
        {
            let s = |k: &str| row.get(k).and_then(toml::Value::as_str).map(str::to_string);
            let published = row.get("published").and_then(toml::Value::as_bool) == Some(true);
            if !published || row.get("manual").is_some() {
                continue; // an unpublished old name is renamed in place, a manual row is never written by the tool
            }
            let (Some(old), Some(new), Some(repo)) = (s("old"), s("new"), s("repo")) else {
                return Err("a [[pair]] row lacks old, new or repo".into());
            };
            pairs.push(Pair { old, new, repo });
        }
        Ok(Self { data, pairs })
    }

    /// The published rows of one repo.
    #[must_use]
    pub fn of_repo(&self, repo: &str) -> Vec<&Pair> {
        self.pairs.iter().filter(|p| p.repo == repo).collect()
    }
}
