//! Pattern: Value object (the `config.json` of the generated index: where cargo downloads the crates and where the registry API lives).

/// The registry address decided for R3 (GitHub Pages of the repo `fs-index-crates`); the command takes it as an argument, this is its default.
pub const DEFAULT_REGISTRY_URL: &str = "https://crates.freesynergy.net";

/// The text of `config.json` for the registry at `base` (an `https` address, with or without a trailing slash): `dl` keeps the layout of the old
/// index (`crates/<name>/<name>-<version>.crate`), `api` is the address itself.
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
        "api": base,
    });
    Ok(format!("{value}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_address_gives_the_decided_config() {
        assert_eq!(
            config_json(DEFAULT_REGISTRY_URL).unwrap(),
            "{\"api\":\"https://crates.freesynergy.net\",\"dl\":\"https://crates.freesynergy.net/crates/{crate}/{crate}-{version}.crate\"}\n"
        );
    }

    #[test]
    fn trailing_slash_is_dropped() {
        assert_eq!(
            config_json("https://crates.freesynergy.net/").unwrap(),
            config_json(DEFAULT_REGISTRY_URL).unwrap()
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
