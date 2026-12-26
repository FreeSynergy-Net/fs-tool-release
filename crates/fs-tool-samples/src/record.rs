//! Pattern: Port (`RecordMaker`: where the records of a wish come from) + Value objects (a sample record and its values, the shapes the
//! object host reads from `samples.toml`).
//!
//! The generator of sample records (the one that turns a wish and the declaration defaults into records) is not a dependency of this crate
//! yet; until it is, the command answers every wish with [`NoGenerator`], and a test brings its own fake maker.

use std::collections::BTreeMap;

use crate::limits::reason;
use crate::{MakeError, SheetKind, Wish};

/// One value of a field, in a shape the reader of the object host takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A text (also a date, a reference name or a choice key: the host reads one text each).
    Text(String),
    /// A whole number.
    Integer(i64),
    /// A yes or no.
    Flag(bool),
    /// Several values of a multiple field (scalars only).
    List(Vec<Value>),
    /// A text in several languages (`{ en = "..", de = ".." }`), language tag to text.
    Languages(BTreeMap<String, String>),
    /// The parts of an owned field, each part its fields (scalars or lists of scalars).
    Parts(Vec<BTreeMap<String, Value>>),
    /// A file of the module's `samples/` folder (`{ file = "<name>" }`): the bytes of a blob field.
    File(String),
}

impl Value {
    /// A text value.
    #[must_use]
    pub fn text(text: &str) -> Self {
        Self::Text(text.into())
    }

    /// It holds several values (a list or several parts).
    #[must_use]
    pub fn is_several(&self) -> bool {
        match self {
            Self::List(all) => all.len() > 1,
            Self::Parts(all) => all.len() > 1,
            _ => false,
        }
    }

    /// The scalar texts of this value, for the check of a choice; `None` for languages, parts and files.
    #[must_use]
    pub fn words(&self) -> Option<Vec<String>> {
        match self {
            Self::Text(text) => Some(vec![text.clone()]),
            Self::Integer(n) => Some(vec![n.to_string()]),
            Self::Flag(b) => Some(vec![b.to_string()]),
            Self::List(all) => all
                .iter()
                .map(Self::words)
                .try_fold(Vec::new(), |mut out, one| {
                    out.extend(one?);
                    Some(out)
                }),
            Self::Languages(_) | Self::Parts(_) | Self::File(_) => None,
        }
    }
}

/// One sample record before it gets its id: the name the id is derived from, and its fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleRecord {
    /// The name of the record in its kind (usually the value of the field that names records); the id is derived from it.
    pub name: String,
    /// The fields, field name to value.
    pub fields: BTreeMap<String, Value>,
}

impl SampleRecord {
    /// A record called `name` with no fields yet.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            fields: BTreeMap::new(),
        }
    }

    /// The record with `field` set to `value`.
    #[must_use]
    pub fn with(mut self, field: &str, value: Value) -> Self {
        self.fields.insert(field.into(), value);
        self
    }
}

/// Pattern: Port - makes the records one wish asks for, for one kind of the sheet. The answer must not depend on the clock or on chance.
pub trait RecordMaker {
    /// The records of `wish` for `kind`, at most `wish.count`.
    ///
    /// # Errors
    /// A [`MakeError`] when the wish cannot be met.
    fn records(&self, kind: &SheetKind, wish: &Wish) -> Result<Vec<SampleRecord>, MakeError>;
}

/// The maker the command uses while no generator of sample records is a dependency: every wish is refused by name, never answered with
/// invented records. A module with no wish still gets its (empty) file.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoGenerator;

impl RecordMaker for NoGenerator {
    fn records(&self, kind: &SheetKind, _wish: &Wish) -> Result<Vec<SampleRecord>, MakeError> {
        Err(MakeError::new(reason::NO_GENERATOR, kind.key.as_str()))
    }
}
