//! Pattern: Value Object – one `.md` file of the bundle with its parsed frontmatter and its body, read once.

use crate::finding::PagePath;
use crate::frontmatter::{split, Front, Split};

/// What a file is for the bundle (spec section 3.1: `index.md` and `log.md` are reserved, never concepts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Index,
    Log,
    Concept,
}

#[derive(Debug, Clone)]
pub struct Page {
    pub path: PagePath,
    pub text: String,
    pub front: Front,
    pub body: String,
}

impl Page {
    #[must_use]
    pub fn parse(path: PagePath, text: String) -> Self {
        let (front, body) = match split(&text) {
            Split::Absent => (Front::None, text.clone()),
            Split::Unterminated => (
                Front::Broken("frontmatter block is never closed".to_string()),
                String::new(),
            ),
            Split::Block { yaml, body } => (Front::parse(yaml), body.to_string()),
        };
        Self {
            path,
            text,
            front,
            body,
        }
    }

    #[must_use]
    pub fn role(&self) -> Role {
        match self.path.file_name() {
            "index.md" => Role::Index,
            "log.md" => Role::Log,
            _ => Role::Concept,
        }
    }

    /// The `type` value of the page.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.front.text("type")
    }
}
