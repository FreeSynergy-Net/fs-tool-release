//! Pattern: Value object (the one tiny glob of the data file: `*` inside one path part, `**` over parts, nothing else).

/// Does `pattern` match `path`? `*` matches any run of characters except `/`, `**` matches any run including `/`.
#[must_use]
pub fn matches(pattern: &str, path: &str) -> bool {
    walk(pattern.as_bytes(), path.as_bytes())
}

fn walk(p: &[u8], s: &[u8]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some((b'*', rest)) if rest.first() == Some(&b'*') => {
            let rest = &rest[1..];
            if let Some(after) = rest.strip_prefix(b"/") {
                // `**/name` matches `name` at the start or after a `/`, never in the middle of a part (`NOTname`)
                (0..=s.len()).any(|at| (at == 0 || s[at - 1] == b'/') && walk(after, &s[at..]))
            } else {
                (0..=s.len()).any(|at| walk(rest, &s[at..]))
            }
        }
        Some((b'*', rest)) => {
            let stop = s.iter().position(|&c| c == b'/').unwrap_or(s.len());
            (0..=stop).any(|at| walk(rest, &s[at..]))
        }
        Some((&c, rest)) => s.first() == Some(&c) && walk(rest, &s[1..]),
    }
}
