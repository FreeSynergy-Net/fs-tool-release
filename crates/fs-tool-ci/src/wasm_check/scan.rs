//! Pattern: Scanner (rule R7: OS and run-time-trap tokens in the source of a wasm-listed package, outside items under a unix, windows, target-os, test or non-default feature cfg).

/// The cfg words that gate an item to a native world.
const GATE_WORDS: [&str; 4] = ["unix", "windows", "target_os", "test"];

/// The code of one line: string literals (plain and raw), char literals and a `//` comment are cut out. A `//` inside a string stays inside it.
/// Known limit: a raw string that spans lines is not followed.
fn code_of(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            break;
        }
        if c == '\'' && is_char_literal(&chars, i) {
            i = skip_char_literal(&chars, i);
            continue;
        }
        if c == 'r' && !prev_is_word(&chars, i) {
            let hashes = chars[i + 1..].iter().take_while(|h| **h == '#').count();
            if chars.get(i + 1 + hashes) == Some(&'"') {
                i = skip_raw(&chars, i + 2 + hashes, hashes);
                continue;
            }
        }
        if c == '"' {
            i = skip_plain(&chars, i + 1);
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn prev_is_word(chars: &[char], i: usize) -> bool {
    i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')
}

/// A `'` starts a char literal (`'x'`, `'\n'`, `'"'`), not a lifetime (`'a`).
fn is_char_literal(chars: &[char], i: usize) -> bool {
    matches!(
        (chars.get(i + 1), chars.get(i + 2)),
        (Some('\\'), _) | (Some(_), Some('\''))
    )
}

fn skip_char_literal(chars: &[char], i: usize) -> usize {
    let mut j = i + 1;
    if chars.get(j) == Some(&'\\') {
        j += 1;
    }
    while j < chars.len() && chars[j] != '\'' {
        j += 1;
    }
    j + 1
}

fn skip_plain(chars: &[char], mut j: usize) -> usize {
    while j < chars.len() {
        match chars[j] {
            '\\' => j += 2,
            '"' => return j + 1,
            _ => j += 1,
        }
    }
    chars.len()
}

fn skip_raw(chars: &[char], mut j: usize, hashes: usize) -> usize {
    while j < chars.len() {
        if chars[j] == '"' && chars[j + 1..].iter().take_while(|h| **h == '#').count() >= hashes {
            return j + 1 + hashes;
        }
        j += 1;
    }
    chars.len()
}

/// The feature names a cfg attribute asks for (`feature = "std"` gives `std`).
fn feature_names(attribute: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = attribute;
    while let Some(i) = rest.find("feature") {
        rest = &rest[i + "feature".len()..];
        let after = rest.trim_start();
        if let Some(eq) = after.strip_prefix('=') {
            if let Some(q) = eq.trim_start().strip_prefix('"') {
                if let Some(end) = q.find('"') {
                    out.push(q[..end].to_string());
                }
            }
        }
    }
    out
}

/// True when the cfg attribute at the start of `line` gates its item to a world the wasm build does not see: a whole word of `GATE_WORDS`, or a
/// feature that is not in the default set of the package. `any(` and `not(` are no gate (`any(unix, target_arch = "wasm32")` is open to wasm, `not(unix)` is
/// the wasm side). `defaults` are the default features of the package, closed over the features that they switch on.
fn gated(line: &str, defaults: &[String]) -> bool {
    let l = line.trim();
    if !(l.starts_with("#[cfg(") || l.starts_with("#![cfg(")) {
        return false;
    }
    let end = l.find(']').unwrap_or(l.len());
    let attribute = &l[..end];
    let code = code_of(attribute);
    if code.contains("not(") || code.contains("any(") {
        return false;
    }
    if feature_names(attribute)
        .iter()
        .any(|f| !defaults.contains(f))
    {
        return true;
    }
    code.split(|c: char| !(c.is_alphanumeric() || c == '_'))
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

/// The hits of one file as `(line number, token)`. A gated item is skipped (its braces, or up to its `;`); strings and comments are no code.
#[must_use]
pub fn os_hits(text: &str, tokens: &[String], defaults: &[String]) -> Vec<(usize, String)> {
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
        if gated(raw, defaults) {
            if raw.trim().starts_with("#![") {
                return out;
            }
            let rest = after_attribute(raw);
            armed = true;
            if rest.is_empty() {
                continue;
            }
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
pub fn open_modules(text: &str, defaults: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut gate = false;
    for raw in text.lines() {
        let mut item = raw.trim();
        while item.starts_with("#[") || item.starts_with("#![") {
            gate |= gated(item, defaults);
            item = after_attribute(item);
        }
        let item = item
            .strip_prefix("pub")
            .map_or(item, |r| match r.strip_prefix('(') {
                Some(inner) => inner
                    .split_once(')')
                    .map_or(item, |(_, after)| after.trim_start()),
                None => r.trim_start(),
            });
        if let Some(name) = item
            .strip_prefix("mod ")
            .and_then(|r| r.split("//").next().unwrap_or("").trim().strip_suffix(';'))
        {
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

/// The default feature set of a package manifest, closed over the features that the defaults switch on (`dep:x` and `x/y` entries name no feature of this package).
///
/// # Errors
/// The manifest does not parse: the caller makes that red (an empty set would turn every feature cfg into a gate, fail open).
pub fn default_features(manifest: &str) -> Result<Vec<String>, String> {
    let doc = manifest
        .parse::<toml::Table>()
        .map_err(|e| format!("Cargo.toml does not parse: {e}"))?;
    let Some(features) = doc.get("features").and_then(toml::Value::as_table) else {
        return Ok(Vec::new());
    };
    let list = |name: &str| -> Vec<String> {
        features
            .get(name)
            .and_then(toml::Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut seen: Vec<String> = Vec::new();
    let mut todo = list("default");
    if features.contains_key("default") {
        seen.push("default".into());
    }
    while let Some(f) = todo.pop() {
        if f.starts_with("dep:") || f.contains('/') || seen.contains(&f) {
            continue;
        }
        todo.extend(list(&f));
        seen.push(f);
    }
    Ok(seen)
}
