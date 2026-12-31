//! Pattern: Registry – the add-only list of the checks every KIND of flow must call (`data/required-checks.toml`).
//!
//! Shape: `[[kind]]` with `name` (a word of the caller: `library`, `program`, ...) and `required` (check names). A kind may only GAIN checks; the test
//! `tests/required.rs` holds the list against the closed name list. The list is data of the tool and security class (two advisor rows).

use serde::Deserialize;

use crate::NAMES;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    kind: Vec<Kind>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kind {
    name: String,
    required: Vec<String>,
}

/// The parsed required list.
#[derive(Debug)]
pub struct Required {
    kinds: Vec<Kind>,
}

/// Why the list is refused.
#[derive(Debug, PartialEq, Eq)]
pub enum RequiredError {
    /// The text is no list of the shape.
    Shape(String),
    /// A kind is listed twice.
    DuplicateKind(String),
    /// A kind names a check that is not in the closed list.
    UnknownCheck {
        /// The kind.
        kind: String,
        /// The unknown name.
        check: String,
    },
    /// A kind names the same check twice, or no check at all.
    BadRequired(String),
    /// A kind has an empty name, or the list holds no kind at all.
    EmptyName,
}

impl Required {
    /// Reads and checks the list.
    ///
    /// # Errors
    /// The text has the wrong shape, a kind twice, an unknown or repeated check name, or a kind with no check.
    pub fn parse(text: &str) -> Result<Self, RequiredError> {
        let file: File = toml::from_str(text).map_err(|e| RequiredError::Shape(e.to_string()))?;
        if file.kind.is_empty() {
            return Err(RequiredError::EmptyName);
        }
        let mut seen: Vec<&str> = Vec::new();
        for kind in &file.kind {
            if kind.name.trim().is_empty() {
                return Err(RequiredError::EmptyName);
            }
            if seen.contains(&kind.name.as_str()) {
                return Err(RequiredError::DuplicateKind(kind.name.clone()));
            }
            seen.push(&kind.name);
            let mut names: Vec<&str> = Vec::new();
            for check in &kind.required {
                if !NAMES.contains(&check.as_str()) {
                    return Err(RequiredError::UnknownCheck {
                        kind: kind.name.clone(),
                        check: check.clone(),
                    });
                }
                if names.contains(&check.as_str()) {
                    return Err(RequiredError::BadRequired(kind.name.clone()));
                }
                names.push(check);
            }
            if names.is_empty() {
                return Err(RequiredError::BadRequired(kind.name.clone()));
            }
        }
        Ok(Self { kinds: file.kind })
    }

    /// The checks a kind of flow must call; `None` for a kind that has no list (an unknown kind is refused by the caller).
    #[must_use]
    pub fn for_kind(&self, kind: &str) -> Option<Vec<&str>> {
        self.kinds
            .iter()
            .find(|k| k.name == kind)
            .map(|k| k.required.iter().map(String::as_str).collect())
    }
}
