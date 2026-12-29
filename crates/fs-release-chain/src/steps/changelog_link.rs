//! Pattern: Specification – the newest release section of a `CHANGELOG.md` links to the stability promise page from the major version the data names.

const DATA: &str = include_str!("../../../../data/changelog-link.toml");

/// `(needle, from_major)` of the shipped data file.
fn rule() -> Result<(String, u64), String> {
    let doc: toml::Table = DATA
        .parse()
        .map_err(|e| format!("changelog-link.toml: {e}"))?;
    let needle = doc
        .get("needle")
        .and_then(toml::Value::as_str)
        .ok_or("changelog-link.toml has no `needle`")?;
    let from = doc
        .get("from_major")
        .and_then(toml::Value::as_integer)
        .and_then(|n| u64::try_from(n).ok())
        .ok_or("changelog-link.toml has no `from_major`")?;
    Ok((needle.to_string(), from))
}

/// The lines of the newest release section: after the first `## ` heading that is not an empty `Unreleased` one, up to the next `## ` heading.
fn newest_section(log: &str) -> String {
    let mut lines = log.lines();
    while let Some(h) = lines.by_ref().find_map(|l| l.strip_prefix("## ")) {
        if !h.to_ascii_lowercase().contains("unreleased") {
            return lines
                .take_while(|l| !l.starts_with("## "))
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
    String::new()
}

/// Red text when the release `want` (a version without `v`) needs the link and the newest section of `log` lacks it.
pub(super) fn check(log: &str, want: &str) -> Result<(), String> {
    let (needle, from) = rule()?;
    let major = want
        .split('.')
        .next()
        .and_then(|m| m.parse::<u64>().ok())
        .ok_or_else(|| format!("{want:?} has no major number"))?;
    if major < from || newest_section(log).contains(&needle) {
        return Ok(());
    }
    Err(format!(
        "the newest CHANGELOG section of {want} must link to the stability promise page (a line containing `{needle}`)"
    ))
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn below_the_first_major_nothing_is_demanded() {
        assert!(check("## 0.9.0\n\n- x\n", "0.9.0").is_ok());
    }

    #[test]
    fn from_the_first_major_the_link_is_demanded() {
        assert!(check("## 1.0.0\n\n- x\n", "1.0.0").is_err());
        let log = "## 1.0.0\n\n- see https://x/start/stability-promise/\n\n## 0.9.0\n";
        assert!(check(log, "1.0.0").is_ok());
    }

    #[test]
    fn a_link_in_an_older_section_does_not_count() {
        let log = "## 2.0.0\n\n- x\n\n## 1.0.0\n\n- stability-promise\n";
        assert!(check(log, "2.0.0").is_err());
    }

    #[test]
    fn an_empty_unreleased_heading_on_top_is_skipped() {
        let log = "## Unreleased\n\n## 1.0.0\n\n- stability-promise\n";
        assert!(check(log, "1.0.0").is_ok());
    }
}
