//! Pattern: Specification (the rules one sample value must meet for its field, as the object host's sample start checks them). The make
//! step refuses a fault before it writes; `samples.check` names it with its fix in a file that exists. One rule set for both.

use crate::{SheetKind, Value};

/// The sheet word of a secret field.
pub const SECRET_WORD: &str = "secret";

/// The sheet words of the text objects that take a table of languages (`{ en = "..", de = ".." }`).
pub const LANGUAGE_WORDS: &[&str] = &["line", "prose"];

/// Why a value does not fit its field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The kind has no field of that name (or it is the reserved `id`).
    Unknown,
    /// Several values in a single field.
    Several,
    /// A word that is no choice of the field; the choices it has.
    NoChoice(Vec<String>),
    /// A shape the host's reader refuses (a list of lists, a part holding a table, an empty table, a mixed list).
    Shape,
    /// A table of languages on a field that is no text object (`line` / `prose`).
    LanguagesNotText,
    /// A list of tables (parts) on a field that is not owned.
    PartsNotOwned,
    /// An owned field given as a plain value instead of parts.
    OwnedNotParts,
    /// A secret field: never in a sample.
    Secret,
}

fn scalar(value: &Value) -> bool {
    matches!(value, Value::Text(_) | Value::Integer(_) | Value::Flag(_))
}

fn well_formed(value: &Value) -> bool {
    match value {
        Value::List(all) => all.iter().all(scalar),
        Value::Parts(parts) => parts.iter().all(|part| {
            part.values().all(|v| match v {
                Value::List(all) => all.iter().all(scalar),
                one => scalar(one),
            })
        }),
        Value::Languages(map) => !map.is_empty(),
        Value::Text(_) | Value::Integer(_) | Value::Flag(_) | Value::File(_) => true,
    }
}

/// The first fault of `value` for the field `name` of `kind`; `None`: it fits.
#[must_use]
pub fn field_fault(kind: &SheetKind, name: &str, value: &Value) -> Option<Fault> {
    let Some(field) = kind.field(name).filter(|_| name != "id") else {
        return Some(Fault::Unknown);
    };
    let owned = kind.owned.iter().any(|o| o == name);
    let fault = if field.basic == SECRET_WORD {
        Fault::Secret
    } else if !well_formed(value) {
        Fault::Shape
    } else if matches!(value, Value::Parts(_)) != owned {
        if owned {
            Fault::OwnedNotParts
        } else {
            Fault::PartsNotOwned
        }
    } else if matches!(value, Value::Languages(_))
        && !LANGUAGE_WORDS.contains(&field.basic.as_str())
    {
        Fault::LanguagesNotText
    } else if !field.multiple && !owned && value.is_several() {
        Fault::Several
    } else if !field.choices.is_empty()
        && value
            .words()
            .is_none_or(|words| words.iter().any(|w| !field.choices.contains(w)))
    {
        Fault::NoChoice(field.choices.clone())
    } else {
        return None;
    };
    Some(fault)
}

/// The field the store makes itself (`id`): required, but never given by a sample.
pub const MADE_BY_THE_STORE: &str = "id";

/// The required fields of `kind` that `has` does not name (the store's own `id` left out), in sheet order.
#[must_use]
pub fn missing_required<'a>(
    kind: &'a SheetKind,
    has: &dyn Fn(&str) -> bool,
) -> Vec<&'a crate::SheetField> {
    kind.fields
        .iter()
        .filter(|f| f.required && !(f.read_only && f.name == MADE_BY_THE_STORE) && !has(&f.name))
        .collect()
}

/// A file name of `{ file = ".." }` that may point out of the `samples/` folder: empty, or with a `/`, a `\` or `..` anywhere. The make
/// step never writes one and `samples.check` refuses one, so a file is always directly inside `samples/`.
#[must_use]
pub fn file_name_refused(name: &str) -> bool {
    name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..")
}
