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

    /// How many source lines of a `Cargo.lock` still name the old index (the lines `lock_text` would rewrite).
    #[must_use]
    pub fn lock_count(&self, text: &str) -> usize {
        let from = format!("source = \"registry+{}\"", self.old);
        text.matches(&from).count()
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
