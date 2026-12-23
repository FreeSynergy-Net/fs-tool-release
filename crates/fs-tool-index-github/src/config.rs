//! Pattern: Value object (the `config.json` of the generated index: where cargo downloads the crates and where the registry API lives).

/// The text of `config.json` for the registry at `base` (an `https` address, with or without a trailing slash): `dl` is `<base>/crates/<crate>/<crate>-<version>.crate`: the crate files sit in the
/// folder `crates/` of the crate repository, the folder every reader of an index skips (never mixed into the index files). No `api`: a static Pages host has no publish API.
///
/// # Errors
/// `base` is not an `https://` address, or has a query, a fragment, an @, a space or a control character.
pub fn config_json(base: &str) -> Result<String, String> {
    let base = base.trim_end_matches('/');
    let host = base
        .strip_prefix("https://")
        .ok_or_else(|| format!("the registry address {base:?} must start with https://"))?;
    if host.is_empty()
        || host.chars().any(|c| {
            c.is_control() || c.is_whitespace() || matches!(c, '?' | '#' | '"' | '\\' | '@')
        })
    {
        return Err(format!(
            "the registry address {base:?} is not a plain address"
        ));
    }
    let value = serde_json::json!({
        "dl": format!("{base}/crates/{{crate}}/{{crate}}-{{version}}.crate"),
    });
    Ok(format!("{value}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_decided_address_gives_the_decided_config() {
        assert_eq!(
            config_json("https://repository.freesynergy.net/crates").unwrap(),
            "{\"dl\":\"https://repository.freesynergy.net/crates/crates/{crate}/{crate}-{version}.crate\"}\n"
        );
    }

    #[test]
    fn trailing_slash_is_dropped() {
        assert_eq!(
            config_json("https://repository.freesynergy.net/crates/").unwrap(),
            config_json("https://repository.freesynergy.net/crates").unwrap()
        );
    }

    #[test]
    fn bad_addresses_are_refused() {
        for bad in [
            "http://x.net",
            "crates.net",
            "https://",
            "https://a b",
            "https://a/?q",
            "https://a\"b",
            "https://a\nb",
        ] {
            assert!(config_json(bad).is_err(), "{bad}");
        }
    }
}
