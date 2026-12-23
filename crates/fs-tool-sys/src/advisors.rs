//! Pattern: Specification (the one shape of a reference that names two advisors; the chain and the CI crates ask this one function).

/// True when `text` names at least two different advisors (`Advisor<digits>`): the reference shape of every change of a closed list.
#[must_use]
pub fn names_two_advisors(text: &str) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for (i, _) in text.match_indices("Advisor") {
        let rest = &text[i + "Advisor".len()..];
        let n = rest.chars().take_while(char::is_ascii_digit).count();
        if n > 0 && !seen.contains(&&rest[..n]) {
            seen.push(&rest[..n]);
        }
    }
    seen.len() >= 2
}
