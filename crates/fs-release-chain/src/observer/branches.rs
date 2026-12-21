//! Pattern: Adapter – the output of `git ls-remote --heads` as pairs of head and branch name.

/// The branch prefix the observer watches.
pub const WATCHED: &str = "unreviewed/";

/// `(head, branch)` of every line of `ls-remote` output whose branch starts with the watched prefix.
#[must_use]
pub fn parse_heads(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(sha, name)| {
            let branch = name.strip_prefix("refs/heads/")?;
            branch
                .starts_with(WATCHED)
                .then(|| (sha.to_string(), branch.to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_heads;

    #[test]
    fn keeps_only_unreviewed_heads() {
        let text =
            "aaa\trefs/heads/main\nbbb\trefs/heads/unreviewed/x\nccc\trefs/tags/unreviewed/y\n";
        assert_eq!(
            parse_heads(text),
            vec![("bbb".to_string(), "unreviewed/x".to_string())]
        );
    }
}
