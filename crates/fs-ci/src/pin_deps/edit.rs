//! Pattern: Command (the line editor of `pin-deps`: the minimum of every named crate in one manifest text, a minimum is never lowered).

use std::collections::BTreeMap;

/// What happened to one dependency line.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Changed { from: String, to: String },
    Kept { have: String, asked: String },
}

/// The numbers of a version text (`0.14`, `0.14.4`); missing parts count as 0.
pub(super) fn triple(v: &str) -> Option<[u64; 3]> {
    let mut out = [0; 3];
    let mut parts = v.split('.');
    for slot in &mut out {
        match parts.next() {
            Some(p) => *slot = p.trim().parse().ok()?,
            None => break,
        }
    }
    parts.next().is_none().then_some(out)
}

/// The lowest bound a requirement names: the first comparator that is no upper bound.
fn old_minimum(req: &str) -> Option<[u64; 3]> {
    req.split(',')
        .map(str::trim)
        .filter(|c| !c.starts_with('<'))
        .find_map(|c| triple(c.trim_start_matches(['^', '~', '=', '>', ' '])))
}

/// What to do with a requirement text when `asked` is the new minimum.
fn decide(req: &str, asked: &str) -> Option<Outcome> {
    let want = triple(asked)?;
    let have = old_minimum(req)?;
    Some(if have >= want {
        Outcome::Kept {
            have: req.to_string(),
            asked: asked.to_string(),
        }
    } else {
        Outcome::Changed {
            from: req.to_string(),
            to: asked.to_string(),
        }
    })
}

/// The text between the quotes after `version = "` in `line`, with its byte range.
fn version_value(line: &str) -> Option<(usize, usize)> {
    let at = line.find("version")?;
    let after = &line[at + "version".len()..];
    let eq = after.trim_start().strip_prefix('=')?;
    let q = eq.trim_start().strip_prefix('"')?;
    let start = line.len() - q.len();
    Some((start, start + q.find('"')?))
}

/// The crate a dependency line names: `name = ...` (inline) or a `[...dependencies.name]` header.
fn key_of(line: &str) -> Option<&str> {
    let t = line.trim();
    if let Some(h) = t.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return h
            .rsplit_once("dependencies.")
            .map(|(_, n)| n.trim_matches('"'));
    }
    let (k, _) = t.split_once('=')?;
    Some(k.trim().trim_matches('"'))
}

/// The value of `package = "X"` in `text` (an aliased dependency names its real crate there).
fn package_of(text: &str) -> Option<&str> {
    let at = text.find("package")?;
    let rest = text[at + "package".len()..]
        .trim_start()
        .strip_prefix('=')?;
    let q = rest.trim_start().strip_prefix('"')?;
    q.split('"').next()
}

/// The real crate of a `[...dependencies.KEY]` table: its `package = "X"` line, else the key. `rest` starts after the header line.
fn table_crate<'a>(key: &'a str, rest: &'a str) -> &'a str {
    rest.lines()
        .take_while(|l| !l.trim_start().starts_with('['))
        .find(|l| l.trim_start().starts_with("package"))
        .and_then(package_of)
        .unwrap_or(key)
}

/// The result of editing one manifest text.
#[derive(Debug, Default)]
pub struct Edited {
    /// The new text.
    pub text: String,
    /// What happened per crate (new name).
    pub done: Vec<(String, Outcome)>,
    /// The retired crate names that were renamed to the new one (old, new).
    pub renamed: Vec<(String, String)>,
    /// Retired names whose NEW name already has its own line in the manifest: nothing is renamed there, the owner removes the old line (old, new).
    pub conflicts: Vec<(String, String)>,
}

/// The byte range of the version text of a dependency line: the `version = "..."` of a `[dependencies.KEY]` table line, or of the inline string / inline table of `key = ...`.
fn version_range(line: &str, in_table: bool) -> Option<(usize, usize)> {
    if in_table {
        return version_value(line);
    }
    let (_, rhs) = line.split_once('=')?;
    let base = line.len() - rhs.len();
    if let Some(q) = rhs.trim_start().strip_prefix('"') {
        let start = line.len() - q.len();
        Some((start, start + q.find('"')?))
    } else {
        version_value(rhs).map(|(a, b)| (a + base, b + base))
    }
}

/// A character a crate name is made of.
fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// Replaces the FIRST occurrence of `from` in `line` that stands as a whole crate name (no name character on either side) by `to`.
fn swap(line: &str, from: &str, to: &str) -> String {
    let whole = |i: usize| {
        line[..i].chars().next_back().is_none_or(|c| !name_char(c))
            && line[i + from.len()..]
                .chars()
                .next()
                .is_none_or(|c| !name_char(c))
    };
    match line.match_indices(from).map(|(i, _)| i).find(|&i| whole(i)) {
        Some(i) => format!("{}{to}{}", &line[..i], &line[i + from.len()..]),
        None => line.to_string(),
    }
}

/// True when a `[section]` header is a dependency list (`dependencies`, `dev-dependencies`, `build-dependencies`, `workspace.dependencies`, `target.X.dependencies`).
fn is_dependency_list(header: &str) -> bool {
    let h = header.trim().trim_start_matches('[').trim_end_matches(']');
    h.rsplit('.')
        .next()
        .is_some_and(|last| last.trim_matches('"').ends_with("dependencies"))
}

/// Edits one manifest text: the minimum of every named crate, and a retired crate name that `set` names by its NEW name becomes the new name (key, `package`, `[dependencies.KEY]` header and the feature strings that point at it).
#[must_use]
pub fn edit(text: &str, set: &[(String, String)], retired: &BTreeMap<String, String>) -> Edited {
    let mut e = Edited::default();
    // the name in `set` a dependency on `raw` is pinned under: itself, or its new name when `raw` is retired and the new name is asked
    let named = |raw: &str| -> Option<&str> {
        let ask = |n: &str| set.iter().find(|(m, _)| m == n).map(|(m, _)| m.as_str());
        ask(raw).or_else(|| retired.get(raw).and_then(|n| ask(n)))
    };
    let mut table: Option<&str> = None; // the crate of a `[dependencies.KEY]` table we are inside
    let mut table_old: Option<String> = None; // its retired name, when the table must be renamed
    let mut in_deps = false; // inside a dependency list (a `[features]` key spelled like a crate is no dependency)
                             // the new name already has a line of its own: a rename would write a duplicate key
    let holds = |name: &str| text.lines().any(|l| key_of(l) == Some(name));
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        offset += line.len();
        let t = line.trim_start();
        let mut crate_name: Option<&str> = None;
        let mut line_text = line.to_string();
        if t.starts_with('[') {
            table_old = None;
            in_deps = is_dependency_list(t);
            let real = key_of(line).map(|k| (k, table_crate(k, &text[offset..])));
            table = real.and_then(|(_, r)| named(r));
            if let Some((_, raw)) = real.filter(|(_, r)| table.is_some_and(|n| n != *r)) {
                let new = table.unwrap_or_default();
                if holds(new) {
                    e.conflicts.push((raw.to_string(), new.to_string()));
                    table = None;
                }
            }
            if let Some((key, raw)) = real {
                if table.is_some_and(|n| n != raw) {
                    e.renamed
                        .push((raw.to_string(), table.unwrap_or_default().to_string()));
                    if key == raw {
                        line_text = swap(line, raw, table.unwrap_or_default());
                    } else {
                        table_old = Some(raw.to_string());
                    }
                }
            }
        } else if let Some(n) = table.filter(|_| t.starts_with("version")) {
            crate_name = Some(n);
        } else if let (Some(old), true) = (&table_old, t.starts_with("package")) {
            let new = named(old).unwrap_or(old);
            line_text = swap(line, old, new);
        } else if table.is_none() && in_deps && !t.starts_with('#') {
            if let Some(key) = key_of(line) {
                let raw = package_of(line).unwrap_or(key);
                crate_name = named(raw);
                if let Some(n) = crate_name.filter(|n| *n != raw && holds(n)) {
                    e.conflicts.push((raw.to_string(), n.to_string()));
                    crate_name = None;
                }
                if let Some(n) = crate_name.filter(|n| *n != raw) {
                    e.renamed.push((raw.to_string(), n.to_string()));
                    line_text = if package_of(line).is_some() {
                        let head = line.find("package").unwrap_or(0);
                        format!("{}{}", &line[..head], swap(&line[head..], raw, n))
                    } else {
                        swap(line, raw, n)
                    };
                }
            }
        }
        let line = line_text.as_str();
        let asked = crate_name.and_then(|n| set.iter().find(|(m, _)| m == n));
        let value = asked.and_then(|_| version_range(line, table.is_some()));
        match (asked, value) {
            (Some((name, new)), Some((a, b))) => match decide(&line[a..b], new) {
                Some(Outcome::Changed { from, to }) => {
                    e.text.push_str(&line[..a]);
                    e.text.push_str(&to);
                    e.text.push_str(&line[b..]);
                    e.done.push((name.clone(), Outcome::Changed { from, to }));
                }
                Some(kept) => {
                    e.text.push_str(line);
                    e.done.push((name.clone(), kept));
                }
                None => e.text.push_str(line),
            },
            _ => e.text.push_str(line),
        }
    }
    e.renamed.sort();
    e.renamed.dedup();
    e.conflicts.sort();
    e.conflicts.dedup();
    for (old, new) in &e.renamed {
        for (from, to) in [
            (format!("\"dep:{old}\""), format!("\"dep:{new}\"")),
            (format!("\"{old}/"), format!("\"{new}/")),
            (format!("\"{old}?/"), format!("\"{new}?/")),
        ] {
            e.text = e.text.replace(&from, &to);
        }
    }
    e
}
