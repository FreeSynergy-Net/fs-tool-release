//! Pattern: Facade (the two data files a pointer is judged by, read from the tool's `data/` folder).

use std::fs;
use std::path::Path;

use crate::map::Map;
use crate::retired::{RetiredNames, RETIRED_FILE};

/// The map file name inside the tool's `data/` folder.
pub const MAP_FILE: &str = "rename-stage2-map.toml";

/// The map of published pairs and the list of retired names.
#[derive(Debug, Clone)]
pub struct PointerRules {
    pub map: Map,
    pub retired: RetiredNames,
}

impl PointerRules {
    /// Read both files from `dir` (the `data/` folder of the tool).
    ///
    /// # Errors
    /// A file is missing or malformed.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let retired_path = dir.join(RETIRED_FILE);
        let text = fs::read_to_string(&retired_path)
            .map_err(|e| format!("{}: {e}", retired_path.display()))?;
        Ok(Self {
            map: Map::load(&dir.join(MAP_FILE))?,
            retired: RetiredNames::parse(&text)?,
        })
    }
}
