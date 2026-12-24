//! Pattern: Value Object (the rows of `data/wasm-crates.toml`, read and checked once).

use serde::Deserialize;

/// A package that must compile for wasm32.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub repo: String,
    pub package: String,
    pub reason: String,
    /// Set while the package cannot be checked yet (a dependency is not in the index): counted, not checked; may not be set newly against the base.
    #[serde(default)]
    pub pending: Option<String>,
    /// Who clears the pending mark (required with `pending`).
    #[serde(default)]
    pub pending_owner: Option<String>,
}

/// A listed package that is not OS-free yet: counted, with an owner.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    pub repo: String,
    pub package: String,
    pub reason: String,
    pub owner: String,
    pub ticket: String,
}

/// The whole file.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub exception_ceiling: usize,
    /// The most pending packages; only shrinks (against the base).
    pub pending_ceiling: usize,
    /// The tokens of rule R7 (data, not code).
    pub tokens: Vec<String>,
    #[serde(default, rename = "crate")]
    pub listed: Vec<Listed>,
    #[serde(default)]
    pub exception: Vec<Exception>,
}

impl Data {
    /// Parses and checks the file: reasons, owners and tickets are not empty, a package stands once, an exception is a listed package, the
    /// exceptions do not exceed the ceiling.
    ///
    /// # Errors
    /// The text of the first thing that is wrong.
    pub fn parse(text: &str) -> Result<Self, String> {
        let data: Data = toml::from_str(text).map_err(|e| format!("wasm-crates.toml: {e}"))?;
        if data.tokens.is_empty() || data.tokens.iter().any(|t| t.trim().is_empty()) {
            return Err(
                "tokens: the R7 token list must not be empty or hold an empty token".into(),
            );
        }
        for (i, l) in data.listed.iter().enumerate() {
            if l.reason.trim().is_empty() {
                return Err(format!(
                    "{}/{}: a listed package needs a reason",
                    l.repo, l.package
                ));
            }
            if l.pending.as_ref().is_some_and(|p| p.trim().is_empty()) {
                return Err(format!(
                    "{}/{}: a pending mark needs its reason",
                    l.repo, l.package
                ));
            }
            if l.pending.is_some() && l.pending_owner.as_ref().is_none_or(|o| o.trim().is_empty()) {
                return Err(format!(
                    "{}/{}: a pending mark needs a pending_owner",
                    l.repo, l.package
                ));
            }
            if data.listed[..i]
                .iter()
                .any(|o| o.repo == l.repo && o.package == l.package)
            {
                return Err(format!("{}/{} is listed twice", l.repo, l.package));
            }
        }
        for e in &data.exception {
            if [&e.reason, &e.owner, &e.ticket]
                .iter()
                .any(|s| s.trim().is_empty())
            {
                return Err(format!(
                    "{}/{}: an exception needs reason, owner and ticket",
                    e.repo, e.package
                ));
            }
            if !data
                .listed
                .iter()
                .any(|l| l.repo == e.repo && l.package == e.package)
            {
                return Err(format!(
                    "{}/{}: an exception must be a listed package",
                    e.repo, e.package
                ));
            }
        }
        if data.exception.len() > data.exception_ceiling {
            return Err(format!(
                "{} exceptions, the ceiling is {} (it only shrinks)",
                data.exception.len(),
                data.exception_ceiling
            ));
        }
        if data.pending() > data.pending_ceiling {
            return Err(format!(
                "{} pending packages, the pending ceiling is {} (it only shrinks)",
                data.pending(),
                data.pending_ceiling
            ));
        }
        Ok(data)
    }

    /// True when the package is an exception.
    #[must_use]
    pub fn is_exception(&self, repo: &str, package: &str) -> bool {
        self.exception
            .iter()
            .any(|e| e.repo == repo && e.package == package)
    }

    /// The ratchet against the base file (the data at `origin/main`): the ceiling does not rise, an exception stands in the base too, every listed (repo, package) and every token of the
    /// base is still there. Raising any of these needs a new base, i.e. two advisor rows.
    ///
    /// # Errors
    /// The text of the first widening.
    pub fn ratchet_against(&self, base: &Data) -> Result<(), String> {
        if self.exception_ceiling > base.exception_ceiling {
            return Err(format!(
                "ceiling {} is above the base ceiling {}",
                self.exception_ceiling, base.exception_ceiling
            ));
        }
        if self.pending_ceiling > base.pending_ceiling {
            return Err(format!(
                "pending ceiling {} is above the base {}",
                self.pending_ceiling, base.pending_ceiling
            ));
        }
        for e in &self.exception {
            if !base.is_exception(&e.repo, &e.package) {
                return Err(format!(
                    "{}/{}: a new exception (the base has none for it)",
                    e.repo, e.package
                ));
            }
        }
        for l in &self.listed {
            let was = base
                .listed
                .iter()
                .find(|b| b.repo == l.repo && b.package == l.package);
            if l.pending.is_some() && was.is_some_and(|b| b.pending.is_none()) {
                return Err(format!(
                    "{}/{}: newly pending (the base checks it)",
                    l.repo, l.package
                ));
            }
        }
        for l in &base.listed {
            if !self
                .listed
                .iter()
                .any(|m| m.repo == l.repo && m.package == l.package)
            {
                return Err(format!(
                    "{}/{}: a listed package of the base is dropped or moved",
                    l.repo, l.package
                ));
            }
        }
        for t in &base.tokens {
            if !self.tokens.contains(t) {
                return Err(format!("token `{t}` of the base is dropped"));
            }
        }
        Ok(())
    }

    /// The number of pending packages.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.listed.iter().filter(|l| l.pending.is_some()).count()
    }

    /// The distinct repo names of the listed packages.
    #[must_use]
    pub fn repos(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for l in &self.listed {
            if !out.contains(&l.repo.as_str()) {
                out.push(&l.repo);
            }
        }
        out
    }
}
