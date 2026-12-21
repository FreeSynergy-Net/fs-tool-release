//! Pattern: Value object – the REQUIRED line of step 3 (what it is, used by, a kind of) held as three typed parts.

use serde::{Deserialize, Serialize};

use crate::runs::{KindOf, ObjectKind, UsedBy, WhatIsItRules};

/// The line, complete: the three parts exist or there is no line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhatIsIt {
    object_kind: ObjectKind,
    used_by: UsedBy,
    kind_of: KindOf,
}

impl WhatIsIt {
    #[must_use]
    pub fn new(object_kind: ObjectKind, used_by: UsedBy, kind_of: KindOf) -> WhatIsIt {
        WhatIsIt {
            object_kind,
            used_by,
            kind_of,
        }
    }

    /// True when the users of the line satisfy `rules` (a hand-edited file may not).
    #[must_use]
    pub fn is_enough(&self, rules: &WhatIsItRules) -> bool {
        self.used_by.is_enough(rules)
    }

    /// The line as one sentence part: `object; used by a, b; a kind of x`.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "{}; {}; {}",
            self.object_kind.as_str(),
            self.used_by.users().join(", "),
            self.kind_of.as_str()
        )
    }
}
