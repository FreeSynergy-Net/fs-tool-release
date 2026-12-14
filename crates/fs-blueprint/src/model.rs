//! Pattern: Value object (the blueprint, schema 2: exactly the keys of the addendum, every table `deny_unknown_fields`); `Ci` is a Parameter Object (the one setting of the generated CI), the generator is a Template Method over it (deviation: the template steps are slots, no subclasses).
//! `Replace` (`replaces` of `[program]`) is a value object: the data of one old package; the adapter `package_rpm` / `rpm_spec` turns it into the relation `Obsoletes`.

use crate::package_rpm::needs_package;
use serde::{Deserialize, Serialize};

/// The schema this tool reads. Schema 1 and everything else is refused (no migration, no read path; user rule 2026-11-18).
pub const SCHEMA: i64 = 2;

/// Human text in two languages, each one an MF2 message (ADR 0057). Both are mandatory; the check says which one is missing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Text2 {
    pub en: Option<String>,
    pub de: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Blueprint {
    pub schema: i64,
    pub program: Program,
    pub contract: Contract,
    /// The CI settings of the program (`[ci]`): the fs-release state the generated workflows call and the data job installs the tool from. Absent = the default `skeleton::DEFAULT_RELEASE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci: Option<Ci>,
    #[serde(default)]
    pub module: Vec<Module>,
    /// The data packages (resource sets) the program needs, one `[[data]]` table each. Not written when empty, so the blueprint hash of older manifests stays.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data: Vec<Data>,
    #[serde(default)]
    pub bundle: Vec<Bundle>,
    #[serde(default, rename = "type")]
    pub types: Vec<TypeDef>,
    #[serde(default)]
    pub ruleset: Vec<Ruleset>,
    /// The frontends of the program, one `[[frontend]]` table each (at least one; the layout paths and the standards are unique).
    pub frontend: Vec<Frontend>,
    /// The help texts of the program, one per topic.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub help: Vec<Help>,
    #[serde(default)]
    pub exception: Vec<Exception>,
}

impl Blueprint {
    /// The program's own types (`[[type]]` without `module`), in the order of the file: the order is part of the contract (append-only).
    pub fn own_types(&self) -> impl Iterator<Item = &TypeDef> {
        self.types.iter().filter(|t| t.module.is_none())
    }

    /// The own types that are written at the top level of the contract: all but those that are only nested into another type (those stand inside their parent).
    pub fn top_types(&self) -> impl Iterator<Item = &TypeDef> {
        self.own_types().filter(|t| !self.is_nested(&t.name))
    }

    /// True when a field of an own type nests the type `name`.
    #[must_use]
    pub fn is_nested(&self, name: &str) -> bool {
        self.own_types()
            .flat_map(|t| &t.field)
            .any(|f| f.nested.as_deref() == Some(name))
    }

    /// Rule (Pattern: Specification): the program works without the module `name`: it has a row that is a package ([`needs_package`]) and none of those rows requires it (a required row beats a recommended one).
    #[must_use]
    pub fn only_recommended(&self, name: &str) -> bool {
        let mut rows = self
            .module
            .iter()
            .filter(|m| m.name == name && needs_package(&m.kind))
            .peekable();
        rows.peek().is_some() && rows.all(|m| m.recommended)
    }

    /// The own type of that name.
    #[must_use]
    pub fn own_type(&self, name: &str) -> Option<&TypeDef> {
        self.own_types().find(|t| t.name == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub name: String,
    /// The version of the program, `major.minor.patch` (version = tag rule: the release workflow raises it).
    pub version: String,
    pub skeleton: String,
    pub capability: String,
    pub summary: Text2,
    pub description: Text2,
    pub categories: Vec<String>,
    pub icon: Option<String>,
    /// The older packages this program replaces (`replaces = [{ id = "fs-packages", below = "0.0.23" }]`): `package rpm` writes `Obsoletes: <id> < <below>`, never a `Provides`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<Replace>,
    /// The lowest version of `fs-starter` this program needs (`starter_min = "0.0.11"`, `x.y.z`): a statement of the PROGRAM ("a package says what it needs"); `package rpm` writes `Requires: fs-starter >= <value>`. Never below the floor of the tool (`package_rpm::STARTER_WITH_PROGRAM`, code `starter-min-too-low`); absent = the floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starter_min: Option<String>,
    /// `"fs:link"`: which way the host reaches each part (`*=linked,process`). A key of the HOST (it reads and judges the value from the shipped `scaffold.toml`); the tool carries it and decides nothing by it.
    #[serde(default, rename = "fs:link", skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

/// One replaced package: its name and the first version that is NOT replaced (the last released version plus one, so the old one is replaced, a later one of the same name is not).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Replace {
    pub id: String,
    pub below: String,
    /// The kind of the old MSI (`app`, `module` or `data`): the `UpgradeCode` of an MSI depends on it. Absent = the kind of this program. Only the MSI reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub id: String,
    /// The contracts of fs-interfaces this program provides: only the NAME (the capability key) and the level, never the contract itself.
    #[serde(default)]
    pub provides: Vec<Provide>,
    /// Host only: the level of the form source contract (`fs_interfaces::forms::FORM_SOURCE_LEVEL`) this program speaks; `package rpm` writes `Provides: freesynergy-form-source = <level>`. A test of the program repo keeps it equal to the constant.
    #[serde(default)]
    pub form_source_level: Option<u32>,
}

/// A reference to a contract of fs-interfaces (`capabilities.txt`: key plus level `major.minor`); the contract text lives there, in one place.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Provide {
    pub contract: String,
    pub version: String,
}

/// A module of kind `standard`, `toolkit` or `component`; `kind` stays a word here so the check can name a wrong one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub name: String,
    pub kind: String,
    pub version: String,
    /// `recommended = true` (kind `standard` only): the program works without it. The program package carries `Recommends:` instead of `Requires:`, and the module may feed no place's `source` (only `also`). Not written when false, so the blueprint hash of older manifests stays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recommended: bool,
}

/// A data package the program needs: a set of a kind (`theme`, `icons`, `sounds`, `workflows`) that `package set` makes; the package name comes from the kind (one place: `package_set`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    /// The set folder name.
    pub name: String,
    /// The kind word of the set, as the catalog lists it.
    pub kind: String,
    /// `x.y.z`: the oldest version of the data package that is enough (`Requires: <package> >= x.y.z`).
    pub version: String,
}

/// A bundle: a toolkit as a whole (its parts and the type it serves). There is no `[[component]]` table.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub name: String,
    pub version: String,
    pub parts: Vec<String>,
    pub item: String,
}

/// A data type. With `module` it belongs to that module and carries nothing else; without, it is the program's own type.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypeDef {
    pub name: String,
    pub module: Option<String>,
    pub standard: Option<String>,
    pub envelope: Option<String>,
    pub media_type: Option<String>,
    pub label: Option<Text2>,
    #[serde(default)]
    pub field: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    pub kit: Option<String>,
    pub basic: Option<String>,
    /// An own type that lives inside this one (a child table, a struct inside the struct).
    pub nested: Option<String>,
    /// An own type or the IRI of a type of a standard: a link to something that lives on its own (a link table for a list).
    pub reference: Option<String>,
    pub standard: Option<String>,
    #[serde(default)]
    pub multiple: bool,
    pub words: Option<String>,
    pub label: Text2,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ruleset {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub from: String,
    pub presets: Vec<String>,
    pub default: String,
}

/// `all` or a list of `<Interface>.<method>` / `<Type>.<field>`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Covers {
    Word(String),
    List(Vec<String>),
}

/// One frontend of the program: its standard (id), the forms description (layout) and what it covers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Frontend {
    pub standard: String,
    pub layout: String,
    pub covers: Covers,
    /// `recommended = true`: the program package carries `Recommends:` this frontend package (at most one per program; not set = none is recommended). Not written when false, so the blueprint hash of older manifests stays.
    #[serde(default, skip_serializing_if = "is_false")]
    pub recommended: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
}

/// One help topic with its text in both languages (a missing language is a finding, never an empty text).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Help {
    pub topic: String,
    pub text: Text2,
}

/// A conversation-approved piece of hand-written code. No date field (ADR 0101 E7 with the one addition `paths`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    pub what: String,
    pub why: String,
    pub checked: Vec<String>,
    pub alternatives: Vec<String>,
    pub talk: String,
    pub paths: Vec<String>,
}

/// The `[ci]` table: the state of fs-release (a full commit SHA) the program is pinned to. One value in the manifest, so the generator writes `@<sha>` and the data job installs the tool from the same `<sha>`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ci {
    pub release: String,
}
