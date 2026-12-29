//! Pattern: Strategy with a Template method (the content of the forms description: the part of the rules of the forms host that the blueprint can judge without it,
//! one object per kind of file; `fill` is in `check_fill.rs`).
//!
//! The host reads the file in the exchange form (TOML, format 3 or 4; the runner key `exec` is format 3 only: required there, refused in format 4, `fs-forms-layout` `FORMAT_MIN` and `FORMAT_KNOWN`): the keys of the head are required, an
//! unknown key is an error, and every table of a list carries its element id (`elem`, format 3: the host reports `elem-missing`). Format 1 and 2 are refused by
//! the host (`format-old`, no second reading path), a format above 4 too (`format-newer`). The blueprint does not carry the whole parser; it refuses what the host
//! refuses at the first look, so that `new` never hands out a description the window cannot open.
//! Limits, said honestly: `elem` is checked only on the tables of the seven lists of the head, not on nested tables (`page.place`, `menu.entries`, `view.order`, schemes), and
//! its characters (`elem-invalid`) are the host's to judge; the places, bindings and blocks are not judged at all. `contract` of `requires` and `source` is checked for its
//! spelling only (`name@>=a.b, <c.d`, as `range_bounds` of the host reads it), not for its numbers.

/// The oldest format the host reads (`fs_forms_layout::FORMAT_MIN`; 3 is a subset of 4).
pub const FORMAT_MIN: i64 = 3;

/// The newest format the host reads (`fs_forms_layout::FORMAT_KNOWN`; 4 adds lanes: the key `source` of a binding and module scopes).
pub const FORMAT_KNOWN: i64 = 4;

/// What the blueprint can judge about one kind of description file, without the parser of the forms host.
///
/// Pattern: Strategy (one object per kind; each judges its own head). A new kind is a new object and one line in `KINDS`.
pub(crate) trait Description: Sync {
    /// The word of `kind`.
    fn kind(&self) -> &'static str;

    /// The keys the head must carry (all texts).
    fn required(&self) -> &'static [&'static str];

    /// The keys of the top level the host knows for this kind.
    fn known(&self) -> &'static [&'static str];

    /// What only this kind asks for, after the head.
    fn body(&self, doc: &toml::Table) -> Option<String>;

    /// The cause why the host cannot read `doc`, or `None` when its head is in order.
    fn unreadable(&self, doc: &toml::Table) -> Option<String> {
        if let Some(k) = self.required().iter().find(|k| {
            doc.get(**k)
                .and_then(toml::Value::as_str)
                .is_none_or(str::is_empty)
        }) {
            return Some(format!("key-missing {k}"));
        }
        if let Some(k) = doc.keys().find(|k| !self.known().contains(&k.as_str())) {
            return Some(format!("key-unknown {k}"));
        }
        self.body(doc)
    }
}

/// `kind = "frontend"`: a whole description.
struct Frontend;

/// The lists of the top level whose tables each carry an `elem`.
const LISTS: &[&str] = &[
    "requires", "source", "menu", "page", "action", "view", "message",
];

impl Description for Frontend {
    fn kind(&self) -> &'static str {
        "frontend"
    }

    fn required(&self) -> &'static [&'static str] {
        &["id", "extends", "title"]
    }

    /// `fs-forms-exchange` `read.rs`, `layout_doc`; `sample` is handed to `fs-forms-testdata`.
    fn known(&self) -> &'static [&'static str] {
        &[
            "schema", "kind", "id", "extends", "exec", "title", "style", "requires", "source",
            "menu", "page", "action", "view", "message", "sample",
        ]
    }

    fn body(&self, doc: &toml::Table) -> Option<String> {
        // `exec` (the runner key) is the format 3 head only: format 3 requires it, format 4 has none and refuses it (the program opens as `fs-<name>`;
        // `fs-compositor` `description/read.rs`: `ExecNotInSchema4`).
        let schema = doc.get("schema").and_then(toml::Value::as_integer);
        let exec = doc.get("exec");
        if schema == Some(FORMAT_MIN) {
            if exec.and_then(toml::Value::as_str).is_none_or(str::is_empty) {
                return Some("key-missing exec".to_string());
            }
        } else if exec.is_some() {
            return Some("exec-not-in-schema-4".to_string());
        }
        let tables = || {
            LISTS
                .iter()
                .filter_map(|l| doc.get(*l).and_then(toml::Value::as_array))
                .flatten()
        };
        if tables().any(|t| {
            t.get("elem")
                .and_then(toml::Value::as_str)
                .is_none_or(str::is_empty)
        }) {
            return Some("key-missing elem".to_string());
        }
        for l in ["requires", "source"] {
            let list = doc
                .get(l)
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten();
            for t in list {
                let text = t
                    .get("contract")
                    .and_then(toml::Value::as_str)
                    .unwrap_or_default();
                if !range_spelling_ok(text) {
                    return Some(format!("range-invalid {text}"));
                }
            }
        }
        None
    }
}

/// Every kind of description a program may name as the layout of a frontend (a `template` is no frontend of a program).
const KINDS: &[&dyn Description] = &[&Frontend, &crate::check_fill::Fill];

/// The cause why the host cannot read `text`, or `None` when its head is in order.
#[must_use]
pub fn unreadable(text: &str) -> Option<String> {
    let doc: toml::Table = match text.parse() {
        Ok(d) => d,
        Err(_) => return Some("toml".to_string()),
    };
    match doc.get("schema").and_then(toml::Value::as_integer) {
        Some(FORMAT_MIN..=FORMAT_KNOWN) => {}
        Some(_) => return Some("schema-unsupported".to_string()),
        None => return Some("key-missing schema".to_string()),
    }
    let word = doc.get("kind").and_then(toml::Value::as_str);
    match KINDS.iter().find(|k| Some(k.kind()) == word) {
        Some(kind) => kind.unreadable(&doc),
        None => Some("kind".to_string()),
    }
}

/// The spelling of a contract range: `name@>=a.b, <c.d` (one name, `@`, a lower bound `>=`, comma and one space, an upper bound `<`).
pub(crate) fn range_spelling_ok(text: &str) -> bool {
    let Some((name, req)) = text.split_once('@') else {
        return false;
    };
    let Some(bounds) = req.strip_prefix(">=").and_then(|r| r.split_once(", <")) else {
        return false;
    };
    let version = |v: &str| {
        !v.is_empty()
            && v.split('.').count() <= 3
            && v.split('.')
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    };
    !name.is_empty()
        && !name.contains(char::is_whitespace)
        && version(bounds.0)
        && version(bounds.1)
}
