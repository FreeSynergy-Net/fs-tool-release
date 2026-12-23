//! Pattern: Specification (the one shape of a reference that names two advisors; the chain and the CI crates ask this one function).

/// True when `text` names at least two different advisors (`Advisor<digits>`): the reference shape of every change of a closed list.
#[must_use]
pub fn names_two_advisors(text: &str) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for (i, _) in text.match_indices("Advisor") {
        let rest = &text[i + "Advisor".len()..];
        let n = rest.chars().take_while(char::is_ascii_digit).count();
        // the NUMBER counts: `Advisor1` and `Advisor01` are one advisor
        let number = rest[..n].trim_start_matches('0');
        if n > 0 && !seen.contains(&number) {
            seen.push(number);
        }
    }
    seen.len() >= 2
}

#[cfg(test)]
mod tests {
    use super::names_two_advisors;

    #[test]
    fn two_different_numbers_count() {
        assert!(names_two_advisors("Advisor1+Advisor2"));
        assert!(!names_two_advisors("Advisor3 Advisor3"));
        assert!(!names_two_advisors("Advisor"));
    }

    #[test]
    fn the_same_number_in_another_spelling_is_one_advisor() {
        assert!(!names_two_advisors("Advisor1+Advisor01"));
        assert!(!names_two_advisors("Advisor1 Advisor001"));
        assert!(names_two_advisors("Advisor01+Advisor2"));
    }
}
