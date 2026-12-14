//! Pattern: Value object (one `[[parents]]` row of `commands.toml`: the module that owns a parent kind, the EXACT version of its published `catalog/commands.json` and the sha256 of that file; cut module-sheet D6, MS-3b).
//!
//! The row mirrors the way a module already names another module in its own data (`requires`: `module` plus a version), but a pin says an exact version and a digest, which `requires` (a floor for the RPM) cannot. It is build-time data: the emit drops it, the generated `commands.json` never carries it. Parse, don't validate: a pin that exists is well formed.

use crate::module_commands_fields::{known, rows, PARENT};
use crate::package_module::module_package;
use toml::{Table, Value};

/// A refusal of the parent pins, always with a stable code (`parent-<what>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentRefusal {
    code: &'static str,
    text: String,
}

impl ParentRefusal {
    pub(crate) fn new(code: &'static str, text: impl Into<String>) -> Self {
        Self {
            code,
            text: text.into(),
        }
    }

    /// The stable code: `parent-invalid`, `parent-duplicate`, `parent-missing`, `parent-digest`, `parent-identity`, `parent-store-missing`, `parent-override-ci`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl std::fmt::Display for ParentRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.text, self.code)
    }
}

/// One pinned parent: module, exact version, digest of its published catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParentPin {
    module: String,
    version: String,
    digest: String,
}

impl ParentPin {
    /// # Errors
    /// `parent-invalid` when the module name is unusable, the version is no x.y.z or the digest is no lower case sha256.
    pub(crate) fn parse(module: &str, version: &str, digest: &str) -> Result<Self, ParentRefusal> {
        let bad = |m: String| ParentRefusal::new("parent-invalid", format!("parents: {m}"));
        module_package(module).map_err(bad)?;
        if !crate::form::is_semver(version) {
            return Err(bad(format!("`{module}`: version {version:?} is not x.y.z")));
        }
        let hex = digest.len() == 64
            && digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !hex {
            return Err(bad(format!(
                "`{module}`: digest must be 64 lower case hex digits (sha256 of catalog/commands.json)"
            )));
        }
        Ok(Self {
            module: module.to_owned(),
            version: version.to_owned(),
            digest: digest.to_owned(),
        })
    }

    pub(crate) fn module(&self) -> &str {
        &self.module
    }
    pub(crate) fn version(&self) -> &str {
        &self.version
    }
    pub(crate) fn digest(&self) -> &str {
        &self.digest
    }

    /// Every `[[parents]]` row of a parsed `commands.toml`; a module stands once.
    ///
    /// # Errors
    /// `parent-invalid` for a row that is no pin, `parent-duplicate` for a module named twice.
    pub(crate) fn all(doc: &Table) -> Result<Vec<Self>, ParentRefusal> {
        let mut out: Vec<Self> = Vec::new();
        for row in rows(doc, "parents") {
            known(row, PARENT, "parents").map_err(|m| ParentRefusal::new("parent-invalid", m))?;
            let word = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or_default();
            let pin = Self::parse(word("module"), word("version"), word("digest"))?;
            if out.iter().any(|p| p.module == pin.module) {
                return Err(ParentRefusal::new(
                    "parent-duplicate",
                    format!("parents: module `{}` is pinned twice", pin.module),
                ));
            }
            out.push(pin);
        }
        Ok(out)
    }
}
