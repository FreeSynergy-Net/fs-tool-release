//! Pattern: Derived view (one index from two sources: the imported old versions and the attested new ones; one file per crate, rows in semver order).

use crate::class::Class;
use crate::generate::Report;
use crate::import::{version_order, ImportReport};
use crate::row::{file_text, path_of};

/// Joins the attested rows and the imported rows into one report. A (name, version) in BOTH sources is red (`red["<name> <version>"]`) and the
/// IMPORTED row stays (it is proven equal to the old index; the attested one is dropped). An import that got no row is red under the same key
/// form, with its reason. Nothing else changes: the lists of `attested.red` and `first_seen` carry over.
#[must_use]
pub fn combine(attested: Report, imported: ImportReport) -> Report {
    let mut out = Report {
        red: attested.red,
        first_seen: attested.first_seen,
        ..Report::default()
    };
    for ((name, version), why) in imported.refused {
        red_reason(&mut out.red, format!("{name} {version}"), &why);
    }
    let mut classes = attested.classes;
    let mut rows = imported.rows;
    for list in rows.values() {
        for row in list {
            classes.insert((row.name.clone(), row.vers.clone()), Class::Imported);
        }
    }
    for (name, list) in attested.rows {
        let mine = rows.entry(name.clone()).or_default();
        for row in list {
            if mine.iter().any(|r| r.vers == row.vers) {
                red_reason(
                    &mut out.red,
                    format!("{name} {}", row.vers),
                    "this version is both imported and attested",
                );
            } else {
                mine.push(row);
            }
        }
    }
    for (name, mut list) in rows {
        list.sort_by(|a, b| version_order(&a.vers, &b.vers));
        out.files.insert(path_of(&name), file_text(&list));
        out.rows.insert(name, list);
    }
    out.classes = classes;
    out
}

/// Adds a reason under `key`; a second reason under the same key is kept after the first, never overwrites it.
fn red_reason(red: &mut std::collections::BTreeMap<String, String>, key: String, why: &str) {
    red.entry(key)
        .and_modify(|old| {
            old.push_str("; ");
            old.push_str(why);
        })
        .or_insert_with(|| why.to_string());
}
