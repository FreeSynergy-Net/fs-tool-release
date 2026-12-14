//! Pattern: Facade + Guard (where the parent kinds of a build come from: the `[[parents]]` pins of the module's own `commands.toml` resolved in a `ParentStore`, plus the local-dev override `--parent FILE`; MS-3b).
//!
//! The pins are the one source of a release: the CI sets `--parents-dir` and never `--parent`. `--parent FILE` (an unpinned catalog, no digest) exists only for a developer, and when the CI signal is set it is refused (`parent-override-ci`), so no release can rest on it.

use crate::module_commands::SOURCE;
use crate::package_module::read_plain;
use crate::parent_pin::{ParentPin, ParentRefusal};
use crate::parent_store::ParentStore;
use crate::pinned_kinds::PinnedKinds;
use std::path::{Path, PathBuf};

/// Pattern: Strategy (whether the process runs in a CI: the real one reads the environment, a test says it).
pub trait CiSignal {
    fn is_ci(&self) -> bool;
}

/// `CI` or `GITHUB_ACTIONS` set and not empty, `false` or `0` (the rule of `scripts/identity-check`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessEnv;

impl CiSignal for ProcessEnv {
    fn is_ci(&self) -> bool {
        ["CI", "GITHUB_ACTIONS"].iter().any(|name| {
            std::env::var(name).is_ok_and(|v| {
                !matches!(v.trim().to_ascii_lowercase().as_str(), "" | "false" | "0")
            })
        })
    }
}

/// The sources of parent kinds one command was given.
#[derive(Debug, Clone)]
pub struct ParentSource {
    in_ci: bool,
    store: Option<ParentStore>,
    overrides: Vec<PathBuf>,
}

impl ParentSource {
    #[must_use]
    pub fn new(ci: &dyn CiSignal) -> Self {
        Self {
            in_ci: ci.is_ci(),
            store: None,
            overrides: Vec::new(),
        }
    }

    /// `--parents-dir DIR`: the store the pins are resolved in.
    pub fn set_store(&mut self, root: PathBuf) {
        self.store = Some(ParentStore::new(root));
    }

    /// `--parent FILE`: a local-dev catalog without a pin.
    ///
    /// # Errors
    /// `parent-override-ci` when the CI signal is set.
    pub fn add_override(&mut self, file: PathBuf) -> Result<(), ParentRefusal> {
        if self.in_ci {
            return Err(ParentRefusal::new(
                "parent-override-ci",
                "--parent is a local override and is refused in the CI: pin the parent in [[parents]] of commands.toml and give --parents-dir",
            ));
        }
        self.overrides.push(file);
        Ok(())
    }

    /// The published kinds for the module folder: its pins (digest-checked) and the overrides.
    ///
    /// # Errors
    /// A text with the stable code of the refusal; a source that is no TOML is left to the emit, which names it.
    pub fn published(&self, folder: &Path) -> Result<PinnedKinds, String> {
        let mut kinds = PinnedKinds::new();
        for pin in self.pins(folder).map_err(|r| r.to_string())? {
            let store = self.store.as_ref().ok_or_else(|| {
                ParentRefusal::new(
                    "parent-store-missing",
                    format!(
                        "parent `{}` is pinned: say where the catalogs are with --parents-dir DIR",
                        pin.module()
                    ),
                )
                .to_string()
            })?;
            let text = store.catalog(&pin).map_err(|r| r.to_string())?;
            kinds
                .pin(&text)
                .map_err(|m| format!("parent `{}`: {m} (parent-invalid)", pin.module()))?;
        }
        for file in &self.overrides {
            let bytes = read_plain(file)?;
            let text = String::from_utf8(bytes).map_err(|e| format!("{}: {e}", file.display()))?;
            kinds
                .pin(&text)
                .map_err(|m| format!("{}: {m}", file.display()))?;
        }
        Ok(kinds)
    }

    /// The pins the folder's `commands.toml` says; without a store, an override stands for them (local dev).
    fn pins(&self, folder: &Path) -> Result<Vec<ParentPin>, ParentRefusal> {
        let file = folder.join(SOURCE);
        if std::fs::symlink_metadata(&file).is_err()
            || (self.store.is_none() && !self.overrides.is_empty())
        {
            return Ok(Vec::new());
        }
        let text = read_plain(&file)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        text.parse::<toml::Table>()
            .map_or_else(|_| Ok(Vec::new()), |doc| ParentPin::all(&doc))
    }
}
