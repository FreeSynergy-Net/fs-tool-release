//! Pattern: Specification – does a verdict cell grant the TAG of one version? Only the phrasings the reviewers use for a
//! grant count, and any sentence that holds the tag back wins. Everything unclear is no grant.

/// Words that hold a tag back, wherever they stand.
const HELD: &[&str] = &[
    "no tag",
    "tag not",
    "not tag",
    "not to tag",
    "tag is not",
    "not yet",
    "not covered",
    "not for tag",
    "not for the tag",
    "tag waits",
    "tag gated",
];

/// The cell without parentheses, lower case, one space between words.
fn flat(verdict: &str) -> String {
    let mut depth = 0usize;
    let mut out = String::new();
    for c in verdict.to_ascii_lowercase().chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// True when `text` starts with exactly `version` (`v0.0.1` is not `v0.0.10`).
fn is_version(text: &str, version: &str) -> bool {
    text.strip_prefix(version).is_some_and(|rest| {
        let mut c = rest.chars();
        match c.next() {
            None => true,
            Some('.') => !c.next().is_some_and(|d| d.is_ascii_alphanumeric()),
            Some(n) => !(n.is_ascii_alphanumeric() || n == '-' || n == '+'),
        }
    })
}

/// True when the verdict grants the tag `tag` (`v0.3.0`): `YES to TAG v0.3.0` anywhere, or `and TAG v0.3.0` / `+ TAG
/// v0.3.0` in the first sentence.
#[must_use]
pub fn grants(verdict: &str, tag: &str) -> bool {
    // `no tag move` is about moving a tag, not about setting it.
    let all = verdict.to_ascii_lowercase().replace("no tag move", "");
    if HELD.iter().any(|h| all.contains(h)) {
        return false;
    }
    let text = flat(verdict);
    let version = tag.to_ascii_lowercase();
    let first_end = [". ", "; "]
        .iter()
        .filter_map(|e| text.find(e))
        .min()
        .unwrap_or(text.len());
    text.match_indices("tag ").any(|(at, word)| {
        if !is_version(&text[at + word.len()..], &version) {
            return false;
        }
        let before = text[..at].trim_end();
        before.ends_with("yes to")
            || (at < first_end
                && [" and", " +", " and to"]
                    .iter()
                    .any(|c| before.ends_with(c)))
    })
}
