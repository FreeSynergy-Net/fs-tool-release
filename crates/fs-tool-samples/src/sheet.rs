//! Pattern: Adapter (the module sheet `catalog/commands.json`, read ONCE by the typed catalog of the object host, becomes the few facts the
//! make step needs: the module, its contract, and per kind its key, its object type and its fields). Deviation: none.

use fs_kernel_module::{CatalogField, CatalogKind, ModuleCatalog};

use crate::limits::{reason, SHEET_TEXT_MAX};
use crate::rules::SECRET_WORD;
use crate::MakeError;

/// One field of a kind, as far as a sample value is checked against it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetField {
    /// The field name (`labels`).
    pub name: String,
    /// The word of its basic type (`text`, `reference`, `choice`, ...).
    pub basic: String,
    /// It holds several values.
    pub multiple: bool,
    /// Only the host writes it (`id`, `published`, ...): a sample never sets it.
    pub read_only: bool,
    /// The keys of a `choice`; empty for any other basic type.
    pub choices: Vec<String>,
    /// It must be given (the host refuses a record without it, unless only the host writes it).
    pub required: bool,
    /// The object type a `reference` points at (`Person`).
    pub target: Option<String>,
}

impl SheetField {
    /// A single, editable field of basic type `basic`.
    #[must_use]
    pub fn new(name: &str, basic: &str) -> Self {
        Self {
            name: name.into(),
            basic: basic.into(),
            multiple: false,
            read_only: false,
            choices: Vec::new(),
            required: false,
            target: None,
        }
    }
}

/// One kind of the sheet: its key (the table name in `samples.toml`), its object type and every field (inherited ones included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetKind {
    /// The kind key (`sounds`).
    pub key: String,
    /// The name of the type description of its records (`Sound`); a wish names a kind by it.
    pub object: Option<String>,
    /// Every field, in sheet order; the written file follows this order.
    pub fields: Vec<SheetField>,
    /// The owned fields: their records go with their owner, so a sample gives them as parts (a list of tables).
    pub owned: Vec<String>,
}

impl SheetKind {
    /// The field named `name`.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&SheetField> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// The facts of one module sheet the make step reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    /// The module name (`sound`): the written file says `source = "<module>.sample"`.
    pub module: String,
    /// The contract name: a wish belongs to this module when its source names this contract.
    pub contract: String,
    /// The kinds, in sheet order.
    pub kinds: Vec<SheetKind>,
}

impl Sheet {
    /// The kind whose object type is `object`.
    #[must_use]
    pub fn kind_of_object(&self, object: &str) -> Option<&SheetKind> {
        self.kinds
            .iter()
            .find(|k| k.object.as_deref() == Some(object))
    }

    /// The kind with the key `key`.
    #[must_use]
    pub fn kind(&self, key: &str) -> Option<&SheetKind> {
        self.kinds.iter().find(|k| k.key == key)
    }

    /// The sheet of the text of a `catalog/commands.json`, read by the typed catalog of `fs-kernel-module` (the reader of the host).
    ///
    /// # Errors
    /// `samples.sheet-too-large` above [`SHEET_TEXT_MAX`]; `samples.sheet-unreadable` with the code and path the reader names.
    pub fn from_catalog(text: &str) -> Result<Self, MakeError> {
        if text.len() > SHEET_TEXT_MAX {
            return Err(MakeError::new(
                reason::SHEET_TOO_LARGE,
                format!("{} bytes", text.len()),
            ));
        }
        let catalog = ModuleCatalog::parse(text)
            .map_err(|p| MakeError::new(reason::SHEET_UNREADABLE, p.to_string()))?;
        Ok(Self {
            module: catalog.module.to_string(),
            contract: catalog.contract.to_string(),
            kinds: catalog.kinds.iter().map(kind_of).collect(),
        })
    }
}

fn kind_of(kind: &CatalogKind) -> SheetKind {
    SheetKind {
        key: kind.kind.to_string(),
        object: kind.object.as_ref().map(ToString::to_string),
        fields: kind.fields.iter().map(field_of).collect(),
        owned: kind.owned.iter().map(ToString::to_string).collect(),
    }
}

fn field_of(field: &CatalogField) -> SheetField {
    SheetField {
        name: field.name.to_string(),
        // a field with the secret mark reads as the word `secret`: the rules treat both the same (never in a sample)
        basic: if field.secret.is_some() {
            SECRET_WORD.into()
        } else {
            field.basic.word().into()
        },
        multiple: field.multiple,
        read_only: field.read_only,
        choices: field.choices.iter().map(ToString::to_string).collect(),
        required: field.required,
        target: field.target.as_ref().map(ToString::to_string),
    }
}
