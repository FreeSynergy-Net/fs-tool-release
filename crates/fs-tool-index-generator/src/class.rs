//! Pattern: Value object (the class of every `.crate` of a generated index: attested or imported, with its provenance; the producer writes it, the publish step reads it and never infers it).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::generate::Report;

/// Where the bytes of one version come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Class {
    /// Built by a release workflow and attested.
    Attested {
        /// The repo of the release (`Owner/name`).
        repository: String,
        /// The tag of the release.
        tag: String,
        /// The 40-hex commit of the signer workflow.
        signer_commit: String,
    },
    /// An old-index crate that is served unchanged and is not attested.
    Imported,
}

fn hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The text of `crates-class.tsv`: one line per row of the report, TAB separated, `name version class sha256 provenance`, sorted by name and version.
/// The provenance of an attested row is `https://github.com/<Owner/name>#<tag>#<signer commit>`, that of an imported row `import:<import commit>`.
///
/// # Errors
/// A row without a class, a class without a row, a signer commit or an import commit that is not 40 lower-case hex digits, or text with a TAB or a
/// line break in it, a repository or tag with a `#` (the separator of the provenance) (the class is never inferred and the line is never ambiguous).
pub fn class_file(report: &Report, import_commit: &str) -> Result<String, String> {
    let mut rows: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for list in report.rows.values() {
        for row in list {
            rows.insert((&row.name, &row.vers), &row.cksum);
        }
    }
    if let Some(extra) = report
        .classes
        .keys()
        .find(|(n, v)| !rows.contains_key(&(n.as_str(), v.as_str())))
    {
        return Err(format!("{} {} has a class but no row", extra.0, extra.1));
    }
    let mut out = String::new();
    for ((name, vers), cksum) in rows {
        let class = report
            .classes
            .get(&(name.to_string(), vers.to_string()))
            .ok_or_else(|| format!("{name} {vers} has a row but no class"))?;
        let (word, provenance) = match class {
            Class::Attested {
                repository,
                tag,
                signer_commit,
            } => {
                if repository.contains('#') || tag.contains('#') {
                    return Err(format!(
                        "{name} {vers}: the repository or the tag holds a `#`, the separator of the provenance"
                    ));
                }
                if !hex(signer_commit, 40) {
                    return Err(format!("{name} {vers}: the signer commit is no 40-hex sha"));
                }
                (
                    "attested",
                    format!("https://github.com/{repository}#{tag}#{signer_commit}"),
                )
            }
            Class::Imported => {
                if !hex(import_commit, 40) {
                    return Err("the import commit is no 40-hex sha".to_string());
                }
                ("imported", format!("import:{import_commit}"))
            }
        };
        if provenance.contains(['\t', '\n', '\r']) {
            return Err(format!(
                "{name} {vers}: the provenance holds a TAB or a line break"
            ));
        }
        let _ = writeln!(out, "{name}\t{vers}\t{word}\t{cksum}\t{provenance}");
    }
    Ok(out)
}

/// The import triples of the report as `[[crate]]` entries (`name`, `version`, `sha256`), sorted, one entry for every IMPORTED row: the text a
/// reviewed commit appends to the import list of the publish repo. The hash is the checksum of the old index row, never recomputed here.
///
/// # Errors
/// A class that has no row.
pub fn import_triples(report: &Report) -> Result<String, String> {
    let mut out = String::new();
    let mut triples: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for ((name, vers), class) in &report.classes {
        if *class != Class::Imported {
            continue;
        }
        let row = report
            .rows
            .get(name)
            .and_then(|list| list.iter().find(|r| &r.vers == vers))
            .ok_or_else(|| format!("{name} {vers} has a class but no row"))?;
        triples.insert((name, vers), &row.cksum);
    }
    for ((name, vers), cksum) in triples {
        let _ = write!(
            out,
            "[[crate]]\nname = \"{name}\"\nversion = \"{vers}\"\nsha256 = \"{cksum}\"\n\n"
        );
    }
    Ok(out)
}
