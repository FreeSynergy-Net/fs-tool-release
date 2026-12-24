//! Pattern: Scanner (rule R7: OS and run-time-trap tokens in the source of a wasm-listed package, outside items under a unix, windows, target-os or test cfg).

/// The cfg words that gate an item to a native world.
const GATE_WORDS: [&str; 4] = ["unix", "windows", "target_os", "test"];

/// The code of one line: quoted strings (their text is data, never a call) and a `//` comment are cut out. A `//` inside a string stays inside it.
fn code_of(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    let mut escaped = false;
    let mut previous = ' ';
    for c in text.chars() {
        if inside {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                inside = false;
            }
            continue;
        }
        if c == '"' {
            inside = true;
        } else if c == '/' && previous == '/' {
            out.pop();
            break;
        } else {
            out.push(c);
        }
        previous = c;
    }
    out
}

fn without_strings(text: &str) -> String {
    code_of(text)
}

/// True when the cfg attribute at the start of `line` gates its item to a native world: a whole word of `GATE_WORDS` in the predicate and
/// no `any(` or `not(` (an `any(unix, target_arch = "wasm32")` is open to wasm, a `not(unix)` is the wasm side).
fn gated(line: &str) -> bool {
    let l = line.trim();
    if !(l.starts_with("#[cfg(") || l.starts_with("#![cfg(")) {
        return false;
    }
    let end = l.find(']').unwrap_or(l.len());
    let predicate = without_strings(&l[..end]);
    if predicate.contains("not(") || predicate.contains("any(") {
        return false;
    }
    // `feature = "x"` is a gate too: the scan reads the default build, a non-default feature is not part of it.
    let has_feature = l[..end].contains("feature");
    has_feature
        || predicate
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|w| GATE_WORDS.contains(&w))
}

fn braces(line: &str) -> (i64, i64) {
    let count = |c: char| i64::try_from(line.matches(c).count()).unwrap_or(0);
    (count('{'), count('}'))
}

/// What follows the closing `]` of an attribute on the same line (the item itself when the attribute stands in front of it).
fn after_attribute(line: &str) -> &str {
    line.find(']').map_or("", |i| line[i + 1..].trim())
}

/// The hits of one file as `(line number, token)`. A gated item is skipped (its braces, or up to its `;`); comments are skipped.
#[must_use]
pub fn os_hits(text: &str, tokens: &[String]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut skip_depth: Option<i64> = None;
    let mut armed = false;
    for (n, raw) in text.lines().enumerate() {
        let code = code_of(raw);
        let line = code.as_str();
        if let Some(d) = skip_depth {
            let (o, c) = braces(line);
            let d = d + o - c;
            skip_depth = if d > 0 { Some(d) } else { None };
            continue;
        }
        let mut item = line;
        if gated(line) {
            if line.trim().starts_with("#![") {
                return out;
            }
            let rest = after_attribute(line);
            if rest.is_empty() {
                armed = true;
                continue;
            }
            armed = true;
            item = rest;
        } else if armed && line.trim().starts_with("#[") {
            continue;
        }
        if armed {
            let (o, c) = braces(item);
            if o > c {
                skip_depth = Some(o - c);
                armed = false;
            } else if o > 0 || item.trim_end().ends_with(';') {
                armed = false;
            }
            continue;
        }
        for t in tokens {
            if line.contains(t.as_str()) {
                out.push((n + 1, t.clone()));
            }
        }
    }
    out
}

/// The names of the `mod name;` declarations of a file that are NOT gated (the modules of the default build); a gated declaration is left out.
#[must_use]
pub fn open_modules(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut gate = false;
    for raw in text.lines() {
        let code = code_of(raw);
        let mut item = code.trim();
        while item.starts_with("#[") || item.starts_with("#![") {
            gate |= gated(item);
            item = after_attribute(item);
        }
        let item = item.strip_prefix("pub ").unwrap_or(item);
        let item = item.strip_prefix("pub(crate) ").unwrap_or(item);
        if let Some(name) = item.strip_prefix("mod ").and_then(|r| r.strip_suffix(';')) {
            if !gate {
                out.push(name.trim().to_string());
            }
        }
        if !item.is_empty() {
            gate = false;
        }
    }
    out
}
