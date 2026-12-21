//! Pattern: Value object (parse, don't validate) – the three typed parts of the required `what-is-it` line: what sort of
//! thing it is, who uses it, and what it is a kind of. The allowed words and counts come from the profile.

use serde::{Deserialize, Serialize};

use crate::runs::{RunError, WhatIsItRules};

/// object | value | variant | profile (the words are data).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectKind(String);

impl ObjectKind {
    /// # Errors
    /// `err.object-kind` when the word is not in the profile.
    pub fn parse(word: &str, rules: &WhatIsItRules) -> Result<ObjectKind, RunError> {
        if rules.object_kinds.iter().any(|k| k == word) {
            Ok(ObjectKind(word.to_string()))
        } else {
            Err(RunError::new(
                "err.object-kind",
                &[word, &rules.object_kinds.join(", ")],
            ))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The users of the thing: the profile's number of them, or fewer with a stated reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedBy {
    users: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    single_user_reason: Option<String>,
}

impl UsedBy {
    /// # Errors
    /// `err.users-many` above the maximum, `err.users-few` below the minimum without a reason, `err.users-empty` for no
    /// user or a blank name.
    pub fn parse(
        users: &[String],
        reason: Option<&str>,
        rules: &WhatIsItRules,
    ) -> Result<UsedBy, RunError> {
        let users: Vec<String> = users.iter().map(|u| u.trim().to_string()).collect();
        if users.is_empty() || users.iter().any(String::is_empty) {
            return Err(RunError::new("err.users-empty", &[]));
        }
        if users.len() > rules.max_users {
            return Err(RunError::new(
                "err.users-many",
                &[&rules.max_users.to_string()],
            ));
        }
        let reason = reason.map(str::trim).filter(|r| !r.is_empty());
        if users.len() < rules.min_users && reason.is_none() {
            return Err(RunError::new(
                "err.users-few",
                &[&rules.min_users.to_string()],
            ));
        }
        Ok(UsedBy {
            users,
            single_user_reason: reason.map(str::to_string),
        })
    }

    /// True when the line has enough users for `rules`, or fewer with a reason.
    #[must_use]
    pub fn is_enough(&self, rules: &WhatIsItRules) -> bool {
        self.users.len() >= rules.min_users || self.single_user_reason.is_some()
    }

    #[must_use]
    pub fn users(&self) -> &[String] {
        &self.users
    }
}

/// What the thing is a kind of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KindOf(String);

impl KindOf {
    /// # Errors
    /// `err.kind-of` when the text is blank.
    pub fn parse(text: &str) -> Result<KindOf, RunError> {
        let text = text.trim();
        if text.is_empty() {
            Err(RunError::new("err.kind-of", &[]))
        } else {
            Ok(KindOf(text.to_string()))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{KindOf, ObjectKind, UsedBy};
    use crate::runs::WhatIsItRules;

    fn rules() -> WhatIsItRules {
        WhatIsItRules {
            object_kinds: vec!["object".into(), "value".into()],
            min_users: 2,
            max_users: 3,
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn object_kind_must_be_in_the_profile() {
        assert!(ObjectKind::parse("value", &rules()).is_ok());
        assert!(ObjectKind::parse("thing", &rules()).is_err());
    }

    #[test]
    fn users_are_two_to_three_or_one_with_a_reason() {
        let r = rules();
        assert!(UsedBy::parse(&names(&["a", "b"]), None, &r).is_ok());
        assert!(UsedBy::parse(&names(&["a"]), None, &r).is_err());
        assert!(UsedBy::parse(&names(&["a"]), Some("   "), &r).is_err());
        let one = UsedBy::parse(&names(&["a"]), Some("first of its sort"), &r).unwrap();
        assert!(one.is_enough(&r));
        assert!(UsedBy::parse(&names(&["a", "b", "c", "d"]), None, &r).is_err());
        assert!(UsedBy::parse(&[], None, &r).is_err());
        assert!(UsedBy::parse(&names(&["a", " "]), None, &r).is_err());
    }

    #[test]
    fn kind_of_is_not_blank() {
        assert!(KindOf::parse(" ").is_err());
        assert_eq!(KindOf::parse(" x ").unwrap().as_str(), "x");
    }
}
