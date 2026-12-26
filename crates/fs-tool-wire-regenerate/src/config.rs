//! The config of one contract crate: which schemas, where they are, where the generated code goes, and which imported schema
//! folders come from which crate.
//!
//! Pattern: Value Object - read once from `capnp-gen.toml` (parse, don't validate: a bad file is refused with the line's reason, never
//! half used). One file per contract crate; the generator itself knows no schema name and no output folder.

use std::collections::HashMap;

/// A schema folder the contract imports from another crate (`import "/annotations.capnp"`).
#[derive(Debug, PartialEq, Eq)]
pub struct Import {
    /// Which folder: a name the generator knows (`annotations`), or a `dir` relative to the config file.
    pub source: Source,
    /// The file id of the schema file the generated code refers to (its `@0x...` line), as written in that schema.
    pub file_id: u64,
    /// The Rust crate path the generated code uses for it (`fs_core_contract`).
    pub crate_name: String,
}

/// Where the folder of an import is found.
#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    /// The annotation file of the generators (`$Cli.secret` and the like).
    Annotations,
    /// A folder next to this crate, relative to the config file.
    Dir(String),
}

/// The whole config.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    /// The folder with the schema files, relative to the config file.
    pub schema_dir: String,
    /// The folder the generated files are written to, relative to the config file.
    pub output_dir: String,
    /// The schema names, without `.capnp`; one generated file `<name>_capnp.rs` each, in this order.
    pub schemas: Vec<String>,
    /// The imported folders.
    pub imports: Vec<Import>,
}

impl Config {
    /// The provide map of the code generator: file id -> crate path.
    #[must_use]
    pub fn provide_map(&self) -> HashMap<u64, String> {
        self.imports
            .iter()
            .map(|i| (i.file_id, i.crate_name.clone()))
            .collect()
    }

    /// Parse the text of `capnp-gen.toml`.
    ///
    /// # Errors
    /// A text that is no TOML, a missing or mistyped key, an unknown key, a schema name that is no plain name or is listed twice, an
    /// import with no or two sources, or a file id that is no number.
    pub fn parse(text: &str) -> Result<Self, String> {
        let table: toml::Table = text.parse().map_err(|e| format!("capnp-gen.toml: {e}"))?;
        for key in table.keys() {
            if !["schema_dir", "output_dir", "schemas", "import"].contains(&key.as_str()) {
                return Err(format!("capnp-gen.toml: unknown key `{key}`"));
            }
        }
        let text_of = |key: &str| {
            table
                .get(key)
                .and_then(toml::Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| format!("capnp-gen.toml: `{key}` must be a text"))
        };
        let schemas: Vec<String> = table
            .get("schemas")
            .and_then(toml::Value::as_array)
            .ok_or("capnp-gen.toml: `schemas` must be a list of names")?
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or("capnp-gen.toml: a schema name must be a text".to_owned())
            })
            .collect::<Result<_, _>>()?;
        if schemas.is_empty() {
            return Err("capnp-gen.toml: `schemas` is empty".into());
        }
        for (i, name) in schemas.iter().enumerate() {
            let plain = !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !plain {
                return Err(format!(
                    "capnp-gen.toml: schema name {name:?} is no plain name"
                ));
            }
            if schemas[..i].contains(name) {
                return Err(format!("capnp-gen.toml: schema `{name}` is listed twice"));
            }
        }
        let mut imports = Vec::new();
        if let Some(list) = table.get("import") {
            for entry in list
                .as_array()
                .ok_or("capnp-gen.toml: `import` must be a list of tables")?
            {
                imports.push(Self::import(entry)?);
            }
        }
        Ok(Self {
            schema_dir: text_of("schema_dir")?,
            output_dir: text_of("output_dir")?,
            schemas,
            imports,
        })
    }

    fn import(entry: &toml::Value) -> Result<Import, String> {
        let t = entry
            .as_table()
            .ok_or("capnp-gen.toml: an `import` is a table")?;
        for key in t.keys() {
            if !["name", "dir", "file_id", "crate"].contains(&key.as_str()) {
                return Err(format!("capnp-gen.toml: import: unknown key `{key}`"));
            }
        }
        let source = match (
            t.get("name").and_then(toml::Value::as_str),
            t.get("dir").and_then(toml::Value::as_str),
        ) {
            (Some("annotations"), None) => Source::Annotations,
            (None, Some(dir)) if !dir.is_empty() => Source::Dir(dir.to_owned()),
            (Some(other), None) => {
                return Err(format!(
                    "capnp-gen.toml: import name `{other}` is not known (annotations)"
                ));
            }
            _ => {
                return Err("capnp-gen.toml: an import has exactly one of `name` and `dir`".into());
            }
        };
        let id_text = t.get("file_id").and_then(toml::Value::as_str).ok_or(
            "capnp-gen.toml: import: `file_id` must be a text like \"0x916f_ad50_f1c1_4440\"",
        )?;
        let digits = id_text
            .strip_prefix("0x")
            .ok_or("capnp-gen.toml: import: `file_id` starts with 0x")?
            .replace('_', "");
        let file_id = u64::from_str_radix(&digits, 16)
            .map_err(|_| format!("capnp-gen.toml: import: `file_id` {id_text:?} is no number"))?;
        let crate_name = t
            .get("crate")
            .and_then(toml::Value::as_str)
            .filter(|c| {
                !c.is_empty()
                    && c.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            })
            .ok_or("capnp-gen.toml: import: `crate` must be a Rust crate name (lower-case, `_`)")?
            .to_owned();
        Ok(Import {
            source,
            file_id,
            crate_name,
        })
    }
}
