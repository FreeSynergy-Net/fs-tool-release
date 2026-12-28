//! Pattern: Specification (the registry switch of one repo as TEXT rules, std only: the old crate repository URL becomes the new sparse source in
//! `.cargo/config.toml` and in the source lines of `Cargo.lock`; versions and checksums are never touched). Read by `fs-ci pin-deps --registry`
//! (it writes the files) and by the frozen-repos guard of `fs-release-chain` (it recognises exactly this change and nothing else).

/// The two addresses of one switch: the old git index and the new sparse repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    /// The old index URL as written in `.cargo/config.toml` (`https://github.com/<org>/<repo>`, no `registry+`).
    pub old: String,
    /// The new repository URL (`https://host/path`, https only); the sparse source is `sparse+<new>/`.
    pub new: String,
}

impl Switch {
    /// A switch, or the reason an address is refused (the new one must be a plain https URL; the old one must not be a `registry+` or `sparse+` source).
    ///
    /// # Errors
    /// An address that is empty, has a space, quote or control character, a new address that is not `https://`, or an old one with a source prefix.
    pub fn new(old: &str, new: &str) -> Result<Self, String> {
        let plain = |u: &str| {
            !u.is_empty()
                && !u
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '@')
        };
        if !plain(old) || !plain(new) {
            return Err(
                "an address is empty or has a space, quote, `@` or control character".into(),
            );
        }
        if !new.starts_with("https://") {
            return Err("the new address must start with https://".into());
        }
        if old.starts_with("registry+") || old.starts_with("sparse+") {
            return Err(
                "the old address is the plain URL, without a `registry+` or `sparse+` prefix"
                    .into(),
            );
        }
        Ok(Self {
            old: old.trim_end_matches('/').into(),
            new: new.trim_end_matches('/').into(),
        })
    }

    fn sparse(&self) -> String {
        format!("sparse+{}/", self.new)
    }

    /// The new text of a `.cargo/config.toml`: every quoted old URL becomes the sparse source, except in a `[patch."<old>"]` header (that block is
    /// reported, never rewritten: a patch of the old index has no new address).
    #[must_use]
    pub fn config_text(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for line in text.split_inclusive('\n') {
            if line.trim_start().starts_with("[patch.") {
                out.push_str(line);
            } else {
                out.push_str(
                    &line
                        .replace(
                            &format!("\"{}\"", self.old),
                            &format!("\"{}\"", self.sparse()),
                        )
                        .replace(
                            &format!("\"{}/\"", self.old),
                            &format!("\"{}\"", self.sparse()),
                        ),
                );
            }
        }
        out
    }

    /// The new text of a `Cargo.lock`: only `source = "registry+<old>"` lines change (versions and checksums stay).
    #[must_use]
    pub fn lock_text(&self, text: &str) -> String {
        let from = format!("source = \"registry+{}\"", self.old);
        text.replace(&from, &format!("source = \"{}\"", self.sparse()))
    }

    /// Whether `new` is exactly the switch of `old` for a `Cargo.lock`: only the source lines changed, nothing else (names, versions, checksums equal).
    #[must_use]
    pub fn lock_is_switch(&self, old: &str, new: &str) -> bool {
        new != old && new == self.lock_text(old)
    }

    /// Whether `new` is exactly the switch of `old` for a `.cargo/config.toml` (a `[patch.*]` line never counts as switched).
    #[must_use]
    pub fn config_is_switch(&self, old: &str, new: &str) -> bool {
        new != old && new == self.config_text(old)
    }
}

/// How many `source = "..."` lines of a `Cargo.lock` name the old index `old` (R5 count; needs no new address). Counted forms, each with and without
/// a trailing slash: `registry+<old>` (what cargo writes for the old git index) and `sparse+<old>` (a lock that was already switched to the old address
/// by mistake); a count is red rather than falsely 0, so the doubtful spellings are counted too. Any other spelling is not a source line of that address.
#[must_use]
pub fn count_old_lines(old: &str, text: &str) -> usize {
    let old = old.trim_end_matches('/');
    text.lines()
        .filter(|l| {
            let l = l.trim();
            ["registry+", "sparse+"].iter().any(|p| {
                let a = format!("source = \"{p}{old}\"");
                let b = format!("source = \"{p}{old}/\"");
                l == a || l == b
            })
        })
        .count()
}

/// The old address alone, checked (no new address needed for a count): plain https text, no space, quote, `@` or control character, no `registry+` or
/// `sparse+` prefix; returned without a trailing slash.
///
/// # Errors
/// The reason the address is refused.
pub fn check_old(old: &str) -> Result<String, String> {
    if old.is_empty()
        || old
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '@')
    {
        return Err("the address is empty or has a space, quote, `@` or control character".into());
    }
    if !old.starts_with("https://") {
        return Err("the old address must start with https://".into());
    }
    Ok(old.trim_end_matches('/').to_string())
}

/// How many lines of a `.cargo/config.toml` name the old index (the address in quotes, with or without a trailing slash; a `[patch."<old>"]` header counts
/// too: it is a leftover that breaks after the old index is gone).
#[must_use]
pub fn count_old_config_lines(old: &str, text: &str) -> usize {
    let old = old.trim_end_matches('/');
    let (a, b) = (format!("\"{old}\""), format!("\"{old}/\""));
    text.lines()
        .filter(|l| l.contains(&a) || l.contains(&b))
        .count()
}
