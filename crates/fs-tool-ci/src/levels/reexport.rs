//! Pattern: Parser (the re-exports of a Rust source text: `pub use` trees, braced groups over several lines, attributes, `pub extern crate`, and the local aliases that stand for another crate).

use std::collections::BTreeMap;

/// The first path segment of one use tree (`fs_core_time::X`, `::fs_core_time::X`, `fs_core_time`) as a crate name (`fs-core-time`); `None` for `crate`, `self`, `super`.
fn first_crate(tree: &str) -> Option<String> {
    let t = tree.trim_start();
    let t = t.strip_prefix("::").unwrap_or(t);
    let first: String = t
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if first.is_empty() || ["crate", "self", "super"].contains(&first.as_str()) {
        return None;
    }
    Some(first.replace('_', "-"))
}

/// The crates a use tree reaches: a braced group `{a::X, b::{Y, Z}}` is read item by item, any other tree names one crate.
fn tree_crates(tree: &str, out: &mut Vec<String>) {
    let t = tree.trim();
    let Some(inner) = t.strip_prefix('{') else {
        out.extend(first_crate(t));
        return;
    };
    let inner = inner.strip_suffix('}').unwrap_or(inner);
    let (mut depth, mut start) = (0_usize, 0_usize);
    for (n, c) in inner.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                tree_crates(&inner[start..n], out);
                start = n + 1;
            }
            _ => {}
        }
    }
    tree_crates(&inner[start..], out);
}

/// The attributes `#[..]` in front of an item on the same line are skipped.
fn without_attributes(mut code: &str) -> &str {
    while let Some(rest) = code.trim_start().strip_prefix("#[") {
        let mut depth = 1_usize;
        let mut end = None;
        for (n, c) in rest.char_indices() {
            match c {
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(n + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { return "" };
        code = &rest[end..];
    }
    code.trim_start()
}

/// The text of a `use` or `extern crate` statement of a line (with the rest of its lines up to `;`): `(is_pub, is_extern, body)`.
fn statement(lines: &[&str], n: usize) -> Option<(bool, bool, String)> {
    let code = without_attributes(lines[n]);
    if code.starts_with("//") {
        return None;
    }
    let (is_pub, rest) = match code.strip_prefix("pub ") {
        Some(r) => (true, r.trim_start()),
        None => (false, code),
    };
    let (is_extern, rest) = match rest.strip_prefix("use ") {
        Some(r) => (false, r),
        None => (true, rest.strip_prefix("extern crate ")?),
    };
    let mut body = rest.split("//").next().unwrap_or("").to_string();
    let mut next = n + 1;
    while !body.contains(';') && next < lines.len() && next < n + 64 {
        body.push(' ');
        body.push_str(lines[next].split("//").next().unwrap_or(""));
        next += 1;
    }
    Some((
        is_pub,
        is_extern,
        body.split(';').next().unwrap_or("").to_string(),
    ))
}

/// The local names of a source text that stand for another crate: `use fs_x as a;`, `extern crate fs_x as a;` (also `pub`). Name (hyphenated) to crate (hyphenated).
#[must_use]
pub fn local_aliases(text: &str) -> BTreeMap<String, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = BTreeMap::new();
    for n in 0..lines.len() {
        let Some((_, _, body)) = statement(&lines, n) else {
            continue;
        };
        if body.contains('{') {
            continue;
        }
        if let Some((path, name)) = body.split_once(" as ") {
            if let (Some(krate), name) = (first_crate(path), name.trim().replace('_', "-")) {
                if name != "-" && !name.is_empty() {
                    out.insert(name, krate);
                }
            }
        }
    }
    out
}

/// A name of a `pub use` path followed to the crate it stands for: through a local alias (`use fs_x as a`) and through a rename of the manifest (`r = { package = "fs-x" }`).
#[must_use]
pub fn resolve_crate(
    name: &str,
    aliases: &BTreeMap<String, String>,
    renames: &BTreeMap<String, String>,
) -> String {
    let mut current = name.to_string();
    for _ in 0..4 {
        if let Some(next) = aliases.get(&current).or_else(|| renames.get(&current)) {
            if *next == current {
                break;
            }
            current.clone_from(next);
        } else {
            break;
        }
    }
    current
}

/// The re-exports of a source text: `(line of the statement, crate name as written)` for every crate a `pub use` or `pub extern crate` reaches. A statement may run over
/// several lines (a braced group); comments, `pub(crate) use` and plain `use` are not re-exports. A name may still be an alias: see [`resolve_crate`].
#[must_use]
pub fn reexported_crates(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for n in 0..lines.len() {
        let Some((true, is_extern, body)) = statement(&lines, n) else {
            continue;
        };
        let tree = if is_extern {
            body.split(" as ").next().unwrap_or("").to_string()
        } else {
            body
        };
        let mut crates = Vec::new();
        tree_crates(&tree, &mut crates);
        out.extend(crates.into_iter().map(|c| (n + 1, c)));
    }
    out
}
