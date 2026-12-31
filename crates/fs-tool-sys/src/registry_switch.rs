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

    /// The new text of a `Cargo.lock`: only the source of the old index changes (versions and checksums stay): the `source = "registry+<old>"` lines and
    /// the dependency entries of the form `"<name> <version> (registry+<old>)"` that cargo writes when a name has more than one version or source.
    #[must_use]
    pub fn lock_text(&self, text: &str) -> String {
        let from = format!("source = \"registry+{}\"", self.old);
        let in_dependency = format!(" (registry+{})\"", self.old);
        text.replace(&from, &format!("source = \"{}\"", self.sparse()))
            .replace(&in_dependency, &format!(" ({})\"", self.sparse()))
    }

    /// Whether `new` is exactly the switch of `old` for a `Cargo.lock`: only the source lines and the dependency entries that name the old source changed, nothing else (names, versions, checksums equal).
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

/// The identity of the old index inside any spelling of its address: the path of the address (`freesynergy-net/fs-crates`), lowercase, without a trailing
/// slash or `.git`. A line that holds this text names the old index whatever the scheme (`https`, `ssh`, `git+https`, `registry+`, `sparse+`), the host
/// separator (`/` or `:`), the case or a `.git` suffix; the new address (another repository) never holds it. A path with fewer than two parts is refused by
/// [`check_old`], so a count never matches everything.
fn old_key(old: &str) -> String {
    let rest = old.split_once("://").map_or(old, |(_, r)| r);
    let path = rest.split_once('/').map_or("", |(_, p)| p);
    path.trim_end_matches('/')
        .trim_end_matches(".git")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

/// How many lines of a `Cargo.lock` name the old index in ANY spelling (R5 count; needs no new address): `registry+<old>` and `sparse+<old>` (what cargo
/// writes), with or without a trailing slash, a `.git` suffix, another case, an `ssh://` or `git@github.com:` form, a `git+` source: every line that holds
/// the path of the old index counts, because a spelling that counts 0 would be the unsafe side (the old index is deleted on the strength of this count).
#[must_use]
pub fn count_old_lines(old: &str, text: &str) -> usize {
    let key = old_key(old);
    if key.is_empty() {
        return 0;
    }
    text.lines()
        .filter(|l| l.to_ascii_lowercase().contains(&key))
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
    if old_key(old).split('/').filter(|p| !p.is_empty()).count() < 2 {
        return Err("the old address needs an owner and a repository in its path".into());
    }
    Ok(old.trim_end_matches('/').to_string())
}

/// How many lines of a `.cargo/config.toml` name the old index in any spelling (the same rule as [`count_old_lines`]; a `[patch."<old>"]` header and a
/// comment count too: they are leftovers that break or mislead after the old index is gone).
#[must_use]
pub fn count_old_config_lines(old: &str, text: &str) -> usize {
    count_old_lines(old, text)
}
