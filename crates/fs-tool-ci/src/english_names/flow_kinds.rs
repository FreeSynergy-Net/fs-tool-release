//! Pattern: Strategy – more kinds of name, all read from the flow of a workflow file (case labels, `with:` keys, subfields); each is one object behind `NameKind`.

use std::fs;
use std::path::Path;

use super::kinds::{files, has_extension, is_ident, is_workflow, Name, NameKind};
use super::toml_flow::{names as toml_names, Kind};

/// Labels of the cases of a `switch:` (`- <label>:` under it).
pub struct CaseLabels;
/// Keys of the `with:` block of a call.
pub struct WithKeys;
/// Fields below a name: `.input.a.b`, `$context.a.b`, keys of a `set:` block and keys of a jq object `{ key: ... }`.
pub struct Subfields;
/// Quoted one-word literals of the scripts: keys of dict/JSON literals and enumerated values (`"glieder"`, `'gruen'`), in code lines only.
pub struct ScriptLiterals;

impl NameKind for CaseLabels {
    fn label(&self) -> &'static str {
        "case"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        per_workflow(
            root,
            |text| block_children(text, "switch", true),
            Some(Kind::Case),
        )
    }
}

impl NameKind for WithKeys {
    fn label(&self) -> &'static str {
        "with"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        per_workflow(
            root,
            |text| block_children(text, "with", false),
            Some(Kind::With),
        )
    }
}

impl NameKind for Subfields {
    fn label(&self) -> &'static str {
        "subfield"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        per_workflow(
            root,
            |text| {
                let mut out = block_children(text, "set", false);
                for (i, line) in text.lines().enumerate() {
                    for f in path_fields(line).into_iter().chain(object_keys(line)) {
                        out.push((i + 1, f));
                    }
                }
                out
            },
            Some(Kind::Set),
        )
    }
}

impl NameKind for ScriptLiterals {
    fn label(&self) -> &'static str {
        "literal"
    }
    fn names(&self, root: &Path) -> Result<Vec<Name>, String> {
        let mut out = Vec::new();
        for (rel, path) in files(root, |r| r.starts_with("scripts/"))? {
            // an unreadable or non-UTF-8 script is an error, never skipped: a skipped file would hide its names
            let text = fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?;
            for (i, line) in text.lines().enumerate() {
                if line.trim_start().starts_with('#') {
                    continue;
                }
                let all = quoted_words(line);
                let mut flags = 0;
                for lit in all {
                    // the second and later `--flag` of one line are the hidden old aliases of a renamed flag (kept one release)
                    if lit.starts_with("--") {
                        flags += 1;
                        if flags > 1 {
                            continue;
                        }
                    }
                    out.push(Name {
                        text: lit,
                        place: format!("{rel}:{}", i + 1),
                    });
                }
            }
        }
        Ok(out)
    }
}

/// Every `"word"` or `'word'` whose content is one identifier (letters, digits, `-`, `_`).
fn quoted_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    for q in ['"', '\''] {
        for (i, seg) in line.split(q).enumerate() {
            if i % 2 == 1 && is_ident(seg) {
                out.push(seg.to_string());
            }
        }
    }
    out
}

fn per_workflow(
    root: &Path,
    extract: impl Fn(&str) -> Vec<(usize, String)>,
    toml: Option<Kind>,
) -> Result<Vec<Name>, String> {
    let mut out = Vec::new();
    for (rel, path) in files(root, is_workflow)? {
        // an unreadable or non-UTF-8 workflow is an error, never skipped: a skipped file would hide its names
        let text = fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?;
        if let (true, Some(kind)) = (has_extension(&rel, "toml"), toml) {
            for (place, name) in toml_names(&text, kind).map_err(|e| format!("{rel}: {e}"))? {
                out.push(Name {
                    text: name,
                    place: format!("{rel}:{place}"),
                });
            }
        }
        for (line, t) in extract(&text) {
            out.push(Name {
                text: t,
                place: format!("{rel}:{line}"),
            });
        }
    }
    Ok(out)
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The direct children of every block `<header>:`: `key:` lines (or `- key:` lines when `dash`) at the indent of its first child.
fn block_children(text: &str, header: &str, dash: bool) -> Vec<(usize, String)> {
    let head = format!("{header}:");
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.trim() != head {
            continue;
        }
        let base = indent(l);
        let mut child = None;
        for (j, c) in lines.iter().enumerate().skip(i + 1) {
            if c.trim().is_empty() {
                continue;
            }
            let ind = indent(c);
            if ind <= base {
                break;
            }
            if *child.get_or_insert(ind) != ind {
                continue;
            }
            let body = c.trim_start();
            let body = if dash {
                body.strip_prefix("- ")
            } else {
                Some(body)
            };
            if let Some(key) = body.and_then(|b| b.split_once(':')).map(|(k, _)| k) {
                if is_ident(key) {
                    out.push((j + 1, key.to_string()));
                }
            }
        }
    }
    out
}

/// Fields behind `.input.<key>` (second and later) and `$context.<a>.<b>` (all).
fn path_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (marker, skip) in [(".input.", 1), ("$context.", 0)] {
        for rest in line.split(marker).skip(1) {
            let path: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
                .collect();
            out.extend(
                path.split('.')
                    .skip(skip)
                    .filter(|f| !f.is_empty())
                    .map(str::to_string),
            );
        }
    }
    out
}

/// Keys of a jq object (`{ key: ...` or `, key: ...`) in a `${ ... }` expression, outside of double quoted text.
fn object_keys(line: &str) -> Vec<String> {
    let Some(start) = line.find("${") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut quoted = false;
    let mut last = ' '; // last character that is neither a space nor part of a word
    let mut before = ' '; // `last` when the current word began
    let mut word = String::new();
    for c in line[start..].chars() {
        if c == '"' {
            quoted = !quoted;
        }
        if quoted {
            continue;
        }
        if c.is_ascii_alphanumeric() || c == '_' {
            if word.is_empty() {
                before = last;
            }
            word.push(c);
            continue;
        }
        if c == ':' && !word.is_empty() && matches!(before, '{' | ',') {
            out.push(word.clone());
        }
        word.clear();
        if !c.is_whitespace() {
            last = c;
        }
    }
    out
}
