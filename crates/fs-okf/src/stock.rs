//! Pattern: Ratchet – the old stock lists the (page, rule) pairs that fail today; the list may only get shorter: a new failure is red and so is an entry that no longer fails.

use std::collections::BTreeSet;

use crate::finding::{Finding, PagePath, RuleId};

pub const STALE_RULE: &str = "old-stock";

/// The old-stock list: `path<TAB>rule`, one line per pair, `#` comments.
#[derive(Debug, Clone, Default)]
pub struct Stock {
    entries: BTreeSet<(PagePath, RuleId)>,
}

impl Stock {
    /// # Errors
    /// A line without a tab (the text names the line).
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut entries = BTreeSet::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (path, rule) = line
                .split_once('\t')
                .ok_or_else(|| format!("old stock line {}: need `path<TAB>rule`", i + 1))?;
            entries.insert((PagePath::new(path.trim()), RuleId::new(rule.trim())));
        }
        Ok(Self { entries })
    }

    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|(p, r)| format!("{p}\t{r}"))
            .collect()
    }

    /// What is red: findings that are not in the list, and list entries that no finding matches any more.
    #[must_use]
    pub fn judge(&self, findings: &[Finding]) -> Vec<Finding> {
        let mut red: Vec<Finding> = findings
            .iter()
            .filter(|f| !self.entries.contains(&(f.path.clone(), f.rule.clone())))
            .cloned()
            .collect();
        let seen: BTreeSet<(&PagePath, &RuleId)> =
            findings.iter().map(|f| (&f.path, &f.rule)).collect();
        let stale = RuleId::new(STALE_RULE);
        for (path, rule) in &self.entries {
            if !seen.contains(&(path, rule)) {
                red.push(Finding::new(
                    path,
                    &stale,
                    format!("rule `{rule}` no longer fails here: remove the line from the old-stock list"),
                ));
            }
        }
        red.sort();
        red
    }

    /// The list a run would need today (one line per distinct page and rule).
    #[must_use]
    pub fn of(findings: &[Finding]) -> Self {
        Self {
            entries: findings
                .iter()
                .map(|f| (f.path.clone(), f.rule.clone()))
                .collect(),
        }
    }
}
