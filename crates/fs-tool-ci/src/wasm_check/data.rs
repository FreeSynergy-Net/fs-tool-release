//! Pattern: Value Object (the rows of `data/wasm-crates.toml`, read and checked once).

use serde::Deserialize;

/// A package that must compile for wasm32.
#[derive(Deserialize, Debug, Clone)]
pub struct Listed {
    pub repo: String,
    pub package: String,
    pub reason: String,
}

/// A listed package that is not OS-free yet: counted, with an owner.
#[derive(Deserialize, Debug, Clone)]
pub struct Exception {
    pub repo: String,
    pub package: String,
    pub reason: String,
    pub owner: String,
    pub ticket: String,
}

/// The whole file.
#[derive(Deserialize, Debug)]
pub struct Data {
    pub exception_ceiling: usize,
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
        for (i, l) in data.listed.iter().enumerate() {
            if l.reason.trim().is_empty() {
                return Err(format!(
                    "{}/{}: a listed package needs a reason",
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
        Ok(data)
    }

    /// True when the package is an exception.
    #[must_use]
    pub fn is_exception(&self, repo: &str, package: &str) -> bool {
        self.exception
            .iter()
            .any(|e| e.repo == repo && e.package == package)
    }
}
