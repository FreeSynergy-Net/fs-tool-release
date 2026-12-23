//! Pattern: Value object (`data/review-depth.toml`: the classes with their row counts, and the kinds that may be machine).

use std::collections::BTreeMap;

/// One class: its name, how many advisor rows it needs and which kinds belong to it (only the machine class has kinds).
#[derive(Debug, Clone)]
pub struct ClassRow {
    pub name: String,
    pub rows: u32,
    pub kinds: Vec<String>,
}

/// One machine kind: the paths it covers (minus the exceptions), or the proof that has to hold instead of a path.
#[derive(Debug, Clone, Default)]
pub struct Kind {
    pub paths: Vec<String>,
    pub except: Vec<String>,
    pub proof: Option<String>,
}

/// The parsed file.
#[derive(Debug, Clone)]
pub struct Data {
    pub classes: Vec<ClassRow>,
    pub kinds: BTreeMap<String, Kind>,
}

impl Data {
    /// Rows demanded for the class named `name`.
    #[must_use]
    pub fn rows(&self, name: &str) -> Option<u32> {
        self.classes.iter().find(|c| c.name == name).map(|c| c.rows)
    }
}

/// Parses the file.
///
/// # Errors
/// Not TOML, a class or kind that is malformed, one of the three classes missing, or a machine kind named that has no `[kind.*]` table.
pub fn parse(text: &str) -> Result<Data, String> {
    let doc: toml::Table = text
        .parse()
        .map_err(|e| format!("review-depth.toml: {e}"))?;
    let mut classes = Vec::new();
    for c in doc
        .get("class")
        .and_then(toml::Value::as_array)
        .ok_or("review-depth.toml: no [[class]]")?
    {
        classes.push(ClassRow {
            name: str_of(c, "name")?,
            rows: u32::try_from(
                c.get("rows")
                    .and_then(toml::Value::as_integer)
                    .ok_or("a class has no rows")?,
            )
            .map_err(|_| "rows out of range")?,
            kinds: list_of(c, "kinds"),
        });
    }
    // the floors of the row counts are code: a data file can ask for more rows, never for fewer
    for (need, floor) in [("machine", 0), ("normal", 1), ("security", 2)] {
        match classes.iter().find(|c| c.name == need) {
            None => return Err(format!("review-depth.toml: the class {need} is missing")),
            Some(c) if c.rows < floor => {
                return Err(format!(
                "review-depth.toml: the class {need} needs at least {floor} rows, the file says {}",
                c.rows
            ))
            }
            Some(_) => {}
        }
    }
    let mut kinds = BTreeMap::new();
    if let Some(table) = doc.get("kind").and_then(toml::Value::as_table) {
        for (name, k) in table {
            kinds.insert(
                name.clone(),
                Kind {
                    paths: list_of(k, "paths"),
                    except: list_of(k, "except"),
                    proof: k
                        .get("proof")
                        .and_then(toml::Value::as_str)
                        .map(str::to_string),
                },
            );
        }
    }
    for c in &classes {
        if let Some(missing) = c.kinds.iter().find(|k| !kinds.contains_key(*k)) {
            return Err(format!(
                "review-depth.toml: the kind {missing} has no [kind.{missing}] table"
            ));
        }
    }
    Ok(Data { classes, kinds })
}

fn str_of(v: &toml::Value, key: &str) -> Result<String, String> {
    v.get(key)
        .and_then(toml::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("a table has no {key}"))
}

fn list_of(v: &toml::Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .map(str::to_string)
        .collect()
}
