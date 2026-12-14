//! Pattern: Parser (parse, don't validate) – the text of a page becomes a frontmatter mapping or a named error, once; duplicate keys are refused.

use yaml_serde::{Mapping, Value};

/// A page text cut into its frontmatter block and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Split<'a> {
    /// The text does not start with a `---` line.
    Absent,
    /// The block opened but never closed.
    Unterminated,
    /// The raw YAML between the `---` lines and the text after the closing line.
    Block { yaml: &'a str, body: &'a str },
}

/// Split the `---` block off the top of a page text (we do it ourselves, the parser only sees the YAML).
#[must_use]
pub fn split(text: &str) -> Split<'_> {
    let first_len = match text.split_inclusive('\n').next() {
        Some(line) if line.trim_end() == "---" => line.len(),
        _ => return Split::Absent,
    };
    let rest = &text[first_len..];
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Split::Block {
                yaml: &rest[..offset],
                body: &rest[offset + line.len()..],
            };
        }
        offset += line.len();
    }
    Split::Unterminated
}

/// The parsed frontmatter of a page.
#[derive(Debug, Clone, PartialEq)]
pub enum Front {
    None,
    Map(Mapping),
    Broken(String),
}

impl Front {
    /// Parse the raw YAML; anything but a mapping with unique keys is `Broken` with the reason.
    #[must_use]
    pub fn parse(yaml: &str) -> Self {
        match yaml_serde::from_str::<Value>(yaml) {
            Ok(Value::Mapping(map)) => Self::Map(map),
            Ok(Value::Null) => Self::Map(Mapping::new()),
            Ok(_) => Self::Broken("frontmatter is not a mapping".to_string()),
            Err(e) => Self::Broken(format!("frontmatter does not parse: {e}")),
        }
    }

    #[must_use]
    pub fn map(&self) -> Option<&Mapping> {
        match self {
            Self::Map(m) => Some(m),
            _ => None,
        }
    }

    /// A string value of a top-level key.
    #[must_use]
    pub fn text(&self, key: &str) -> Option<&str> {
        self.map()?.get(key)?.as_str()
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.map()?.get(key)
    }
}
