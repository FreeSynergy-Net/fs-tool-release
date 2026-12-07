//! Pattern: Chain of Responsibility (each shape of a finding line is one object; the first that knows the line reads it; a new shape is a new object).
//!
//! Reads the findings (lint + item) from the text output of `cargo-semver-checks` v0.51.0. Fail-closed: a finding line that no shape knows, a finding line outside a
//! `Failed in:` list or a failure header without a finding makes the whole output unreadable.

use anyhow::{bail, ensure, Result};

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub lint: String,
    pub item: String,
}

/// Chain of Responsibility link: one shape of a line under `Failed in:`.
trait LineShape: Sync {
    /// The item of the line (its words), or `None` if the line has another shape.
    fn item(&self, words: &[&str]) -> Option<String>;
}

/// `supertrait <path> of trait <name> in file <location>`: both traits are the identity.
struct Supertrait;

impl LineShape for Supertrait {
    fn item(&self, words: &[&str]) -> Option<String> {
        let ["supertrait", gone, "of", "trait", of, "in", "file", _] = words else {
            return None;
        };
        Some(format!("{gone} of trait {of}"))
    }
}

/// `<kind> <path>, previously in file <location>`.
struct Previously;

impl LineShape for Previously {
    fn item(&self, words: &[&str]) -> Option<String> {
        let [_, path, "previously", "in", "file", _] = words else {
            return None;
        };
        path.strip_suffix(',').map(str::to_string)
    }
}

/// `<kind> <name> in <location>`.
struct NamedIn;

impl LineShape for NamedIn {
    fn item(&self, words: &[&str]) -> Option<String> {
        let [_, name, "in", ..] = words else {
            return None;
        };
        Some((*name).to_string())
    }
}

const SHAPES: [&dyn LineShape; 3] = [&Supertrait, &Previously, &NamedIn];

/// Removes ANSI colour sequences (`ESC [ ... letter`): the CI runner forces colour (`CARGO_TERM_COLOR=always`), so the real output has them around `Failed in:`.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// All findings of a red run.
///
/// # Errors
/// The output cannot be read completely.
pub fn read(out: &str) -> Result<Vec<Finding>> {
    let mut found = Vec::new();
    let mut lint: Option<String> = None;
    let mut in_list = false;
    let mut headers = 0;
    let mut with_items = 0;
    let mut had_item = false;
    for line in strip_ansi(out).lines() {
        let indent = line.len() - line.trim_start().len();
        if let Some(rest) = line.strip_prefix("--- ") {
            with_items += usize::from(had_item);
            had_item = false;
            in_list = false;
            lint = rest
                .strip_prefix("failure ")
                .and_then(|r| r.split(':').next())
                .map(|l| l.trim().to_string());
            headers += usize::from(lint.is_some());
        } else if line.trim() == "Failed in:" {
            in_list = true;
        } else if line.trim().is_empty() {
            in_list = false;
        } else if (in_list && indent < 3) || (headers > 0 && indent == 2) {
            // items are indented by two spaces; the progress lines of the tool (`    Building ...`) follow the last list directly and are indented deeper
            let words: Vec<&str> = line.split_whitespace().collect();
            let item = SHAPES
                .iter()
                .find_map(|s| s.item(&words))
                .filter(|_| in_list && indent == 2);
            let (Some(lint), Some(item)) = (&lint, item) else {
                bail!("unreadable finding line: `{}`", line.trim());
            };
            found.push(Finding {
                lint: lint.clone(),
                item,
            });
            had_item = true;
        } else {
            in_list = false;
        }
    }
    with_items += usize::from(had_item);
    ensure!(
        headers > 0 && headers == with_items,
        "no complete findings in the output ({headers} failure headers, {with_items} with a type list)"
    );
    Ok(found)
}
