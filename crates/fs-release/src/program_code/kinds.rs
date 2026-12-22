//! Pattern: Specification (which files a data package may hold and which code files the limits do not count: both lists read from `data/program-code-data.toml`; what is not on the kinds is only a hint, never code).

use serde::Deserialize;

/// The list shipped with this revision of fs-release.
const EMBEDDED: &str = include_str!("../../../../data/program-code-data.toml");

#[derive(Debug, Deserialize)]
struct Dir {
    path: String,
    #[serde(default)]
    extensions: Vec<String>,
}

/// The kinds of data files of a program.
#[derive(Debug, Deserialize)]
pub struct Kinds {
    #[serde(default)]
    uncounted: Vec<String>,
    #[serde(default)]
    root_files: Vec<String>,
    #[serde(default)]
    root_prefixes: Vec<String>,
    #[serde(default)]
    data_extensions: Vec<String>,
    #[serde(default)]
    dir: Vec<Dir>,
}

impl Kinds {
    /// The list of this revision.
    ///
    /// # Panics
    /// The embedded list is not valid (a test guards it).
    #[must_use]
    pub fn embedded() -> Self {
        Self::parse(EMBEDDED).expect("data/program-code-data.toml is valid")
    }

    /// Parses a list text.
    ///
    /// # Errors
    /// The text is not valid TOML of the list.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// True when the limits do not count this code file: its name is on `uncounted` and its text is TOML (Rust text under such a name is counted).
    #[must_use]
    pub fn is_uncounted(&self, path: &str, text: Option<&str>) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        self.uncounted.iter().any(|u| u == name)
            && text.is_some_and(|t| toml::from_str::<toml::Table>(t).is_ok())
    }

    /// True when a DATA repo (`fs-data-*`) may hold the file: a known kind of program data, or an extension of the data list, in any folder.
    #[must_use]
    pub fn is_data_file(&self, path: &str) -> bool {
        self.is_known(path)
            || std::path::Path::new(path)
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| {
                    self.data_extensions
                        .iter()
                        .any(|e| e.eq_ignore_ascii_case(x))
                })
    }

    /// True when the path is a known kind of data.
    #[must_use]
    pub fn is_known(&self, path: &str) -> bool {
        if !path.contains('/') {
            return self.root_files.iter().any(|f| f == path)
                || self
                    .root_prefixes
                    .iter()
                    .any(|p| path.starts_with(p.as_str()));
        }
        self.dir.iter().any(|d| {
            path.starts_with(&d.path)
                && (d.extensions.is_empty()
                    || std::path::Path::new(path)
                        .extension()
                        .and_then(|x| x.to_str())
                        .is_some_and(|x| d.extensions.iter().any(|e| e.eq_ignore_ascii_case(x))))
        })
    }
}
