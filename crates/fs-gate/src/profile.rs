//! Pattern: Specification as data (a profile lists which checks block, which only note, and what each excuses; a new stage is a new profile).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::check::Check;
use crate::names::{AllowedName, CheckId, ProfileName, Reason};

/// The profiles shipped with this revision (never taken from the repo under inspection).
pub const EMBEDDED: &str = include_str!("../../../data/gate-profiles.toml");

/// What one profile excuses for one check: exact names, or a prefix written with a trailing `*`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allowed(BTreeSet<AllowedName>);

impl Allowed {
    /// `Some` with the excusing entry when the profile excuses this name.
    #[must_use]
    pub fn excuse(&self, name: &AllowedName) -> Option<&AllowedName> {
        self.0.iter().find(|e| match e.0.strip_suffix('*') {
            Some(prefix) => name.0.starts_with(prefix),
            None => e.0 == name.0,
        })
    }
}

/// What a profile does with a check it lists. Closed set; read in one place ([`crate::audit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Block,
    Warn,
}

/// One stored profile. A check that is in neither list is off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    name: ProfileName,
    builds: bool,
    listed: BTreeMap<CheckId, Weight>,
    allow: BTreeMap<CheckId, Allowed>,
}

impl Profile {
    /// Name for the report.
    #[must_use]
    pub fn name(&self) -> &ProfileName {
        &self.name
    }

    /// May a check build the code under this profile?
    #[must_use]
    pub fn builds(&self) -> bool {
        self.builds
    }

    /// Keeps the checks the profile lists.
    #[must_use]
    pub fn select(&self, checks: Vec<Box<dyn Check>>) -> Vec<Box<dyn Check>> {
        checks
            .into_iter()
            .filter(|c| self.listed.contains_key(&c.id()))
            .collect()
    }

    /// What this check excuses here.
    #[must_use]
    pub fn allowed(&self, check: CheckId) -> Allowed {
        self.allow.get(&check).cloned().unwrap_or_default()
    }

    /// How heavy a new finding of this check is (`None`: off).
    #[must_use]
    pub fn weight(&self, check: CheckId) -> Option<Weight> {
        self.listed.get(&check).copied()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    #[serde(default)]
    profile: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    name: String,
    #[serde(default)]
    builds: bool,
    #[serde(default)]
    block: Vec<String>,
    #[serde(default)]
    warn: Vec<String>,
    #[serde(default)]
    allow: BTreeMap<String, Vec<String>>,
}

/// The id behind a text of the data; a typo must not switch a check off.
pub(crate) fn known(ids: &[CheckId], text: &str) -> Result<CheckId, Reason> {
    ids.iter()
        .copied()
        .find(|i| i.text() == text)
        .ok_or_else(|| Reason(format!("unknown check id `{text}`")))
}

fn one(row: Row, ids: &[CheckId]) -> Result<Profile, Reason> {
    let mut listed = BTreeMap::new();
    let lists = [(row.block, Weight::Block), (row.warn, Weight::Warn)];
    for (list, weight) in lists {
        for text in list {
            if listed.insert(known(ids, &text)?, weight).is_some() {
                return Err(Reason(format!("{}: `{text}` listed twice", row.name)));
            }
        }
    }
    let mut allow = BTreeMap::new();
    for (text, names) in row.allow {
        let id = known(ids, &text)?;
        if !listed.contains_key(&id) {
            return Err(Reason(format!(
                "{}: allow for `{text}`, which the profile does not list",
                row.name
            )));
        }
        allow.insert(id, Allowed(names.into_iter().map(AllowedName).collect()));
    }
    Ok(Profile {
        name: ProfileName(row.name),
        builds: row.builds,
        listed,
        allow,
    })
}

/// All stored profiles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profiles(Vec<Profile>);

impl Profiles {
    /// Parses the data.
    ///
    /// # Errors
    /// Not valid TOML of the shape, an unknown check id, a check in both lists, an allow entry for an unlisted check, a name twice.
    pub fn parse(text: &str, ids: &[CheckId]) -> Result<Self, Reason> {
        let data: Data = toml::from_str(text).map_err(|e| Reason(format!("profiles: {e}")))?;
        let mut all: Vec<Profile> = Vec::new();
        for row in data.profile {
            let profile = one(row, ids)?;
            if all.iter().any(|p| p.name == profile.name) {
                return Err(Reason(format!("profile {} twice", profile.name.0)));
            }
            all.push(profile);
        }
        Ok(Self(all))
    }

    /// The profile of this name.
    ///
    /// # Errors
    /// No such profile (never a silent default).
    pub fn named(&self, name: &ProfileName) -> Result<&Profile, Reason> {
        self.0
            .iter()
            .find(|p| &p.name == name)
            .ok_or_else(|| Reason(format!("no profile `{}`", name.0)))
    }
}
