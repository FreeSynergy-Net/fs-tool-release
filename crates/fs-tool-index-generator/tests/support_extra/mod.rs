//! Shared fixtures of the extra list rows: the commits of a test history, a history that answers from a map, one good row, the check.

#![allow(dead_code)] // each test file uses a part

use std::collections::BTreeMap;

use fs_tool_index_generator::{check_extra, ExtraRow, ImportRow, OldIndexHistory};

pub const SOURCE: &str = "247e9fac1111111111111111111111111111111a";
pub const MIDDLE: &str = "1336b9f51111111111111111111111111111111b";
pub const FREEZE: &str = "4c7064c61111111111111111111111111111111c";
pub const EARLIER: &str = "0a1b2c3d1111111111111111111111111111111d";
pub const LATER: &str = "5e5e5e5e1111111111111111111111111111111e";
pub const OUTSIDE: &str = "9999999911111111111111111111111111111111";
pub const SUM: &str = "d6eef3af0487d6eef3af0487d6eef3af0487d6eef3af0487d6eef3af0487abcd";

/// The old index history of a test: lines by commit, and the order of the commits (oldest first).
pub struct History {
    pub lines: BTreeMap<(String, String, String), String>,
    pub order: Vec<&'static str>,
    pub broken: bool,
}

impl History {
    pub fn new() -> Self {
        let mut lines = BTreeMap::new();
        lines.insert(
            (
                MIDDLE.to_owned(),
                "fs-kernel-scene-stage".to_owned(),
                "0.11.0".to_owned(),
            ),
            SUM.to_owned(),
        );
        Self {
            lines,
            order: vec![EARLIER, SOURCE, MIDDLE, FREEZE, LATER],
            broken: false,
        }
    }
}

impl OldIndexHistory for History {
    fn cksum_at(&self, commit: &str, name: &str, version: &str) -> Result<Option<String>, String> {
        if self.broken {
            return Err("the old index could not be read".into());
        }
        Ok(self
            .lines
            .get(&(commit.to_owned(), name.to_owned(), version.to_owned()))
            .cloned())
    }

    fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool, String> {
        if self.broken {
            return Err("the old index could not be read".into());
        }
        let place = |c: &str| self.order.iter().position(|o| *o == c);
        match (place(ancestor), place(descendant)) {
            (Some(a), Some(d)) => Ok(a <= d),
            _ => Ok(false),
        }
    }
}

pub fn row() -> ExtraRow {
    ExtraRow {
        name: "fs-kernel-scene-stage".into(),
        version: "0.11.0".into(),
        sha256: SUM.into(),
        index_commit: MIDDLE.into(),
        reason: "old kernel line, not attested".into(),
    }
}

pub fn check(
    rows: &[ExtraRow],
    imports: &[ImportRow],
    history: &History,
) -> Result<Vec<ImportRow>, BTreeMap<(String, String), String>> {
    check_extra(rows, SOURCE, FREEZE, imports, history)
}
