//! Pattern: Specification (the kind key `forms`: the forms a kind delivers, `<name>@<version>`; the shape of `FormEntry::parse` of fs-interfaces).

use crate::form::is_semver;
use std::collections::BTreeSet;
use toml::Value;

/// The longest form name `FormEntry::parse` takes, in bytes.
const NAME_MAX: usize = 64;

/// The forms a kind delivers (`forms`): a list of `<name>@<version>` words (a lower kebab name that starts with a letter, a `major.minor.patch` version: the shape `FormEntry::parse` of fs-interfaces takes), each name once, at most 64 bytes, no leading zero in a version number. A sheet module without a `forms.json` lists its forms here.
pub(crate) fn forms(v: &Value) -> bool {
    let Some(list) = v.as_array() else {
        return false;
    };
    let mut names = BTreeSet::new();
    list.iter().all(|f| {
        f.as_str()
            .and_then(|s| s.split_once('@'))
            .is_some_and(|(name, ver)| {
                name.len() <= NAME_MAX
                    && name.starts_with(|c: char| c.is_ascii_lowercase())
                    && name.split('-').all(|p| {
                        !p.is_empty()
                            && p.chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                    })
                    && is_semver(ver)
                    && ver.split('.').all(|n| n == "0" || !n.starts_with('0'))
                    && names.insert(name)
            })
    })
}
