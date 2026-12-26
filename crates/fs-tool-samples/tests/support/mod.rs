//! Pattern: none (test helpers): the sound fixture (a copy of the module's generated sheet and a small description), a fake maker of
//! records, and a copy of the shape rules the object host reads `samples.toml` with.
//!
//! Why a copy of the host's rules and not the host: the reader of the object host is private to that program crate (it pulls the store,
//! the service shell and the rights in), and a tool must not depend on a program. The rules are the import format of `samples.toml`
//! (optional `source`, optional `people`, one table array per kind key, each record a non-empty `id` that is unique in its kind, values
//! scalar, list of scalars, list of part tables, a language table or `{ file = ".." }`); this copy checks exactly those, nothing more.
#![allow(dead_code, clippy::missing_panics_doc, clippy::must_use_candidate)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fs_tool_samples::{
    make, MakeError, MakeInput, RecordMaker, SampleRecord, Sheet, SheetKind, Value, Wish,
};
use toml::{Table, Value as Toml};

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

pub fn text(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).expect("fixture")
}

pub fn sound_sheet() -> Sheet {
    Sheet::from_catalog(&text("sound/catalog/commands.json")).expect("the sound sheet reads")
}

fn labels(all: &[&str]) -> Value {
    Value::List(all.iter().map(|l| Value::text(l)).collect())
}

/// The four sample sounds of the sound module, as records.
pub fn sounds() -> Vec<SampleRecord> {
    let one = |name: &str, en: &str, l: &[&str]| {
        SampleRecord::new(name)
            .with("name", Value::text(name))
            .with("description", Value::text(en))
            .with("labels", labels(l))
            .with("licence", Value::text("CC0-1.0"))
            // the two required fields of a media object; `content` is a stand-in reference (samples.check does not judge the value of
            // a reference: that is the typed check of the host)
            .with("content", Value::text(&format!("{name} audio")))
            .with("encodingFormat", Value::text("audio/ogg"))
    };
    vec![
        one(
            "Morning birds",
            "A short field recording: birdsong at dawn.",
            &["field recording", "nature"],
        ),
        one(
            "Rain on a tin roof",
            "Steady rain on a metal roof, a minute of loop.",
            &["ambience", "weather"],
        ),
        one(
            "Door bell",
            "A two-tone door bell, one ring.",
            &["effect", "household"],
        ),
        one(
            "Short melody",
            "Eight bars on a piano, written for the samples.",
            &["music", "piano"],
        ),
    ]
}

/// Pattern: Fake of the port `RecordMaker` (the generator of sample records is no dependency yet): it answers a wish with the first `count`
/// of a fixed list, the same list every time.
pub struct FakeMaker {
    pub records: Vec<SampleRecord>,
}

impl FakeMaker {
    pub fn sounds() -> Self {
        Self { records: sounds() }
    }
}

impl RecordMaker for FakeMaker {
    fn records(&self, _kind: &SheetKind, wish: &Wish) -> Result<Vec<SampleRecord>, MakeError> {
        let count = usize::try_from(wish.count).expect("count");
        Ok(self.records.iter().take(count).cloned().collect())
    }
}

/// A wish for `kind` of `count` records with no row.
pub fn wish(kind: &str, count: u32) -> Wish {
    Wish {
        kind: kind.to_owned(),
        count,
        row: Table::new(),
    }
}

fn scalar(value: &Toml) -> bool {
    !matches!(value, Toml::Array(_) | Toml::Table(_))
}

fn scalars(value: &Toml) -> bool {
    match value {
        Toml::Array(all) => all.iter().all(scalar),
        one => scalar(one),
    }
}

/// The shape rules of the host's reader: `Ok` with the number of records per kind key, or the place of the first fault.
pub fn host_shape(text: &str) -> Result<BTreeMap<String, usize>, String> {
    let root: Table = text
        .parse()
        .map_err(|e: toml::de::Error| e.message().to_owned())?;
    let mut counts = BTreeMap::new();
    for (key, value) in root {
        match key.as_str() {
            "source" if value.is_str() => continue,
            "people" if scalars(&value) => continue,
            "source" | "people" => return Err(key),
            _ => {}
        }
        let Toml::Array(entries) = value else {
            return Err(format!("{key}: not a list of records"));
        };
        let mut seen = Vec::new();
        for entry in entries {
            let Toml::Table(record) = entry else {
                return Err(format!("{key}: not a record"));
            };
            let id = match record.get("id") {
                Some(Toml::String(id)) if !id.is_empty() => id.clone(),
                _ => return Err(format!("{key}: no id")),
            };
            if seen.contains(&id) {
                return Err(format!("{key}.{id}: twice"));
            }
            for (field, value) in record.iter().filter(|(f, _)| f.as_str() != "id") {
                let fits = match value {
                    Toml::Table(one) => !one.is_empty(),
                    Toml::Array(all) if !all.is_empty() && all.iter().all(Toml::is_table) => all
                        .iter()
                        .all(|part| part.as_table().is_some_and(|t| t.values().all(scalars))),
                    other => scalars(other),
                };
                if !fits {
                    return Err(format!("{key}.{id}.{field}"));
                }
            }
            seen.push(id);
        }
        counts.insert(key, seen.len());
    }
    Ok(counts)
}

/// What `make` gives for the sound sheet with `maker` and `wishes`.
pub fn made_with(maker: &dyn RecordMaker, wishes: &[Wish]) -> Result<String, MakeError> {
    let sheet = sound_sheet();
    make(&MakeInput {
        sheet: &sheet,
        wishes,
        people: &[],
        maker,
    })
}

/// What `make` gives for one wish of one record.
pub fn one(record: SampleRecord) -> Result<String, MakeError> {
    made_with(
        &FakeMaker {
            records: vec![record],
        },
        &[wish("sounds", 1)],
    )
}

/// The reason code of a refusal.
pub fn reason_of<T: std::fmt::Debug>(result: Result<T, MakeError>) -> &'static str {
    result.expect_err("refused").reason()
}

/// A sound record called `name` with only the required fields (a stand-in reference for `content`).
pub fn complete(name: &str) -> SampleRecord {
    SampleRecord::new(name)
        .with("content", Value::text(&format!("{name} audio")))
        .with("encodingFormat", Value::text("audio/ogg"))
}
