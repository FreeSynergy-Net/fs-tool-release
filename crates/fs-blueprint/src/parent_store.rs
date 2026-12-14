//! Pattern: Repository + Guard (the local store of published module catalogs: `<root>/<module>/<version>/commands.json`; a pin is resolved by module and version and the file is checked against the pinned digest BEFORE any kind is read from it; MS-3b).
//!
//! Nothing is fetched here: the store is a folder the caller filled (the CI fills it fresh from the tag of the parent, a developer from a local build). A file that is missing, whose sha256 differs from the pin, or that names another module or version than the pin is a build error with a stable code.

use crate::emit::header::sha256_hex;
use crate::package_module::read_plain;
use crate::parent_pin::{ParentPin, ParentRefusal};
use std::path::PathBuf;

/// The folder of published catalogs.
#[derive(Debug, Clone)]
pub struct ParentStore {
    root: PathBuf,
}

impl ParentStore {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// The text of the pinned `commands.json`, digest-checked.
    ///
    /// # Errors
    /// `parent-missing` (no such file), `parent-digest` (sha256 differs from the pin), `parent-identity` (the file names another module or version).
    pub(crate) fn catalog(&self, pin: &ParentPin) -> Result<String, ParentRefusal> {
        let file = self
            .root
            .join(pin.module())
            .join(pin.version())
            .join("commands.json");
        let bytes = read_plain(&file).map_err(|m| {
            ParentRefusal::new(
                "parent-missing",
                format!("parent `{}` {}: {m}", pin.module(), pin.version()),
            )
        })?;
        let text = String::from_utf8(bytes).map_err(|e| {
            ParentRefusal::new("parent-invalid", format!("{}: {e}", file.display()))
        })?;
        let found = sha256_hex(&text)
            .map_err(|c| ParentRefusal::new("parent-invalid", format!("{c:?}")))?;
        if found != pin.digest() {
            return Err(ParentRefusal::new(
                "parent-digest",
                format!(
                    "parent `{}` {}: the catalog has sha256 {found}, the pin says {}",
                    pin.module(),
                    pin.version(),
                    pin.digest()
                ),
            ));
        }
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| {
            ParentRefusal::new("parent-invalid", format!("{}: {e}", file.display()))
        })?;
        if json["module"] != pin.module() || json["version"] != pin.version() {
            return Err(ParentRefusal::new(
                "parent-identity",
                format!(
                    "parent `{}` {}: the catalog says module {}, version {}",
                    pin.module(),
                    pin.version(),
                    json["module"],
                    json["version"]
                ),
            ));
        }
        Ok(text)
    }
}
