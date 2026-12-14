//! Pattern: Repository (`PublishedKinds` of fs-types over published catalogs: the base kind `Object` plus the resolved kinds of the `catalog/commands.json` of other modules, each at the version the caller pinned; cut module-sheet D6).
//!
//! The caller says which catalogs are pinned: the `[[parents]]` of `commands.toml` resolved in a `ParentStore` (digest-checked, `ParentSource`), or a local-dev `--parent FILE`; this crate does not fetch or choose versions. A published kind is read, never re-resolved: its JSON already carries the resolved `fields`. Limit: a published kind comes back without its own `extends` list (fs-types offers no constructor for a resolved description outside the registry), which the child does not need to resolve; a kind of a catalog without `fields` (a hand-written copy) is not a published kind and is skipped.

use crate::module_kinds_fields::field_of_json;
use fs_types::describe::{BaseKinds, PublishedKinds};
use fs_types::{CheckedName, KindName, TypeDescription};
use serde_json::Value as Json;
use std::collections::BTreeMap;

/// The pinned parents: `Object` and the kinds of the catalogs read so far.
#[derive(Debug, Default)]
pub struct PinnedKinds {
    kinds: BTreeMap<KindName, TypeDescription>,
}

impl PinnedKinds {
    /// No pinned catalog: only `Object` is known.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the kinds of one published `commands.json`.
    ///
    /// # Errors
    /// A text when the text is no JSON, a field is no field, or a kind name is already known (also `Object`: nobody shadows the base).
    pub fn pin(&mut self, commands_json: &str) -> Result<&mut Self, String> {
        let json: Json = serde_json::from_str(commands_json).map_err(|e| e.to_string())?;
        let module = json["module"].as_str().unwrap_or_default();
        let kinds = json["kinds"].as_array().into_iter().flatten();
        for entry in kinds.filter(|k| k["fields"].is_array()) {
            let object = entry["object"].as_str().unwrap_or_default();
            let name =
                KindName::parse(object).map_err(|_| format!("`{object}` is no kind name"))?;
            if BaseKinds.kind(&name).is_some() || self.kinds.contains_key(&name) {
                return Err(format!("kind `{name}` is pinned twice or shadows the base"));
            }
            let text = |key: &str| entry[key].as_str().unwrap_or_default();
            let mut done = TypeDescription::new(object, module, text("standard"), text("label"));
            for field in entry["fields"].as_array().into_iter().flatten() {
                done = done.field(field_of_json(field)?);
            }
            self.kinds.insert(name, done);
        }
        Ok(self)
    }
}

impl PublishedKinds for PinnedKinds {
    fn kind(&self, name: &KindName) -> Option<&TypeDescription> {
        BaseKinds.kind(name).or_else(|| self.kinds.get(name))
    }
}
