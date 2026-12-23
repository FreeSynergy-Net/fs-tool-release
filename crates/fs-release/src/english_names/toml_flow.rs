//! Pattern: Adapter (the flow files in the structural TOML form read as the same kinds of name as the old YAML text: step ids, call
//! targets, case labels, `with` keys, `set` keys). One reader per file form, same name kinds, same places (`file:line`).

use super::kinds::is_ident;

/// The `[do.<id>]` header of a step: its id.
pub(super) fn step_id(line: &str) -> Option<String> {
    let inner = line.strip_prefix("[do.")?.strip_suffix(']')?;
    is_ident(inner).then(|| inner.to_string())
}

/// `call = "<target>:<version>@fs"`: the target.
pub(super) fn call_target(line: &str) -> Option<String> {
    let v = line.trim_start().strip_prefix("call = \"")?;
    let target = v.split(':').next()?;
    is_ident(target).then(|| target.to_string())
}

/// The direct children of every `<header>` table of a step (`header` = `switch` or `with` or `set`): the keys of the table itself
/// (`key = ...` lines) and the sub-tables `[do.<step>.<header>.<key>]` (an array of tables `[[...]]` names none; its tables do).
pub(super) fn table_children(text: &str, header: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut inside = false;
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            let h = h.trim_start_matches('[').trim_end_matches(']');
            inside = false;
            let Some(rest) = h.strip_prefix("do.") else {
                continue;
            };
            let mut parts = rest.split('.');
            let (_step, name, child) = (parts.next(), parts.next(), parts.next());
            if name != Some(header) || parts.next().is_some() {
                continue;
            }
            match child {
                Some(c) if is_ident(c) && !t.starts_with("[[") => out.push((i + 1, c.to_string())),
                None if !t.starts_with("[[") => inside = true,
                _ => {}
            }
        } else if inside {
            if let Some((key, _)) = t.split_once(" = ") {
                if is_ident(key) {
                    out.push((i + 1, key.to_string()));
                }
            }
        }
    }
    out
}
