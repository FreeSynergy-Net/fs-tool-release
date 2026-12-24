//! Pattern: Specification – a value switch is a changed line that names the key (helpers of `frozen_repos`).

/// The lines present in one text and not in the other (a value switch is a changed line that names the key).
pub(crate) fn changed_lines<'a>(a: &'a str, b: &'a str) -> Vec<&'a str> {
    let in_b: Vec<&str> = b.lines().collect();
    let in_a: Vec<&str> = a.lines().collect();
    a.lines()
        .filter(|l| !in_b.contains(l))
        .chain(b.lines().filter(|l| !in_a.contains(l)))
        .collect()
}

pub(crate) fn names_key(line: &str, key: &str) -> bool {
    let t = line.trim_start();
    t.strip_prefix(key)
        .is_some_and(|r| r.trim_start().starts_with(['=', ':']))
        || t.contains(&format!("\"{key}\""))
}
