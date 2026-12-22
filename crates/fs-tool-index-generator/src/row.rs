//! Pattern: Value object (one version line of the registry index, the whole line: dependencies, features, `features2`, `v`, links, rust-version).

use std::collections::BTreeMap;

use serde_json::{json, Value};

/// One dependency of an index row, in the form of the sparse registry protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dep {
    /// The name the dependency has in the importing crate (the rename, when `package` is set).
    pub name: String,
    /// The version requirement as Cargo writes it (`^1`).
    pub req: String,
    /// Enabled features, sorted.
    pub features: Vec<String>,
    /// Optional dependency.
    pub optional: bool,
    /// Default features on.
    pub default_features: bool,
    /// The target (`cfg(...)` or a triple), if any.
    pub target: Option<String>,
    /// `normal`, `dev` or `build`.
    pub kind: String,
    /// The index URL of a registry other than ours (`None` = our registry).
    pub registry: Option<String>,
    /// The real package name of a renamed dependency.
    pub package: Option<String>,
}

/// One version line of the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Crate name.
    pub name: String,
    /// Version.
    pub vers: String,
    /// sha256 of the `.crate`.
    pub cksum: String,
    /// Yanked.
    pub yanked: bool,
    /// Dependencies.
    pub deps: Vec<Dep>,
    /// Features that need no `dep:` or `?` syntax.
    pub features: BTreeMap<String, Vec<String>>,
    /// Features with `dep:` or `?/` syntax (format version 2).
    pub features2: BTreeMap<String, Vec<String>>,
    /// `rust-version`, if the crate states one.
    pub rust_version: Option<String>,
    /// The `links` key, if any.
    pub links: Option<String>,
}

impl Row {
    /// A row that only knows its identity and checksum (no dependencies, no features).
    #[must_use]
    pub fn new(name: &str, vers: &str, cksum: &str) -> Self {
        Self {
            name: name.into(),
            vers: vers.into(),
            cksum: cksum.into(),
            yanked: false,
            deps: Vec::new(),
            features: BTreeMap::new(),
            features2: BTreeMap::new(),
            rust_version: None,
            links: None,
        }
    }

    /// The row as a JSON value with stable (sorted) keys; `v` is 2 only when `features2` is used.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let deps: Vec<Value> = self
            .deps
            .iter()
            .map(|d| {
                json!({"name": d.name, "req": d.req, "features": d.features, "optional": d.optional,
                    "default_features": d.default_features, "target": d.target, "kind": d.kind,
                    "registry": d.registry, "package": d.package})
            })
            .collect();
        let mut v = json!({"name": self.name, "vers": self.vers, "deps": deps, "cksum": self.cksum,
            "features": self.features, "yanked": self.yanked, "links": self.links});
        if !self.features2.is_empty() {
            v["v"] = json!(2);
            v["features2"] = json!(self.features2);
        }
        if let Some(r) = &self.rust_version {
            v["rust_version"] = json!(r);
        }
        v
    }

    /// The JSON line of the row.
    #[must_use]
    pub fn line(&self) -> String {
        self.to_value().to_string()
    }

    /// Read a row from one index line (the old index or ours); `None` when the line is not a version line.
    #[must_use]
    pub fn from_line(line: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(line).ok()?;
        let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let map = |k: &str| -> BTreeMap<String, Vec<String>> {
            v.get(k).and_then(Value::as_object).map_or_default(|o| {
                o.iter()
                    .map(|(key, val)| (key.clone(), strings(val)))
                    .collect()
            })
        };
        let deps = v
            .get("deps")
            .and_then(Value::as_array)
            .map_or_default(|a| a.iter().filter_map(dep_of).collect());
        Some(Self {
            name: text("name")?,
            vers: text("vers")?,
            cksum: text("cksum")?,
            yanked: v.get("yanked").and_then(Value::as_bool).unwrap_or(false),
            deps,
            features: map("features"),
            features2: map("features2"),
            rust_version: text("rust_version"),
            links: text("links"),
        })
    }

    /// The row in a comparable form: dependencies sorted, so the ORDER in the file never counts.
    #[must_use]
    pub fn normalized(&self) -> Self {
        let mut n = self.clone();
        n.deps.sort_by(|a, b| {
            (&a.name, &a.kind, &a.target, &a.package)
                .cmp(&(&b.name, &b.kind, &b.target, &b.package))
        });
        n
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map_or_default(|a| {
        a.iter()
            .filter_map(|s| s.as_str().map(str::to_string))
            .collect()
    })
}

fn dep_of(v: &Value) -> Option<Dep> {
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let mut features = strings(v.get("features").unwrap_or(&Value::Null));
    features.sort();
    Some(Dep {
        name: text("name")?,
        req: text("req")?,
        features,
        optional: v.get("optional").and_then(Value::as_bool).unwrap_or(false),
        default_features: v
            .get("default_features")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        target: text("target"),
        kind: text("kind").unwrap_or_else(|| "normal".into()),
        registry: text("registry"),
        package: text("package"),
    })
}

/// A crate name Cargo accepts for the sparse layout: ASCII letters, digits, `-` and `_`, not empty.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The index path of a crate name (Cargo's sparse layout); never panics (a name that is not valid is refused before it gets here).
#[must_use]
pub fn path_of(name: &str) -> String {
    let n: Vec<char> = name.to_ascii_lowercase().chars().collect();
    let part = |a: usize, b: usize| n[a.min(n.len())..b.min(n.len())].iter().collect::<String>();
    let all: String = n.iter().collect();
    match n.len() {
        0 | 1 => format!("1/{all}"),
        2 => format!("2/{all}"),
        3 => format!("3/{}/{all}", part(0, 1)),
        _ => format!("{}/{}/{all}", part(0, 2), part(2, 4)),
    }
}

/// The text of one index file: one line per row, each ended by a newline, in the order given.
#[must_use]
pub fn file_text(rows: &[Row]) -> String {
    rows.iter().fold(String::new(), |mut text, row| {
        text.push_str(&row.line());
        text.push('\n');
        text
    })
}
