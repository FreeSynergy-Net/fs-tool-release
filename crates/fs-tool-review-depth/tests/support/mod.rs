//! Shared fixtures of the kit rows: the data text, a small security list and the class of a head.

#![allow(dead_code)] // each test file uses a part

use fs_tool_allow_list::Listed;
use fs_tool_review_depth::{classify, parse, Change, Class};

pub const TOOL: &str = "FreeSynergy-Net/fs-tool-release";
pub const DATA: &str = r#"
[[class]]
name = "machine"
rows = 0
kinds = ["docs", "checklist", "format", "pins"]
[[class]]
name = "normal"
rows = 1
[[class]]
name = "security"
rows = 2
[kind.docs]
paths = ["*.md", "docs/**", "knowledge/**"]
except = ["CHANGELOG.md", "**/CHANGELOG.md", "README.md"]
[kind.checklist]
paths = ["CHECKLIST.md", "**/CHECKLIST.md"]
[kind.format]
proof = "rustfmt"
[kind.pins]
proof = "pins"
"#;

pub fn security() -> Listed {
    Listed::parse(
        "[[approval.prefix]]\nname = \"fs-signing-\"\nreason = \"signing\"\n[[approval.repo]]\nname = \"fs-lib-vault\"\nreason = \"vault\"\n",
        "",
    )
}

pub fn class_of(changes: &[Change], repo: &str) -> Class {
    classify(
        changes,
        &parse(DATA).expect("data"),
        &security(),
        repo,
        &[TOOL],
    )
    .class
}

pub fn class_in(changes: &[Change], repo: &str, tools: &[&str]) -> Class {
    classify(
        changes,
        &parse(DATA).expect("data"),
        &security(),
        repo,
        tools,
    )
    .class
}

pub fn modified(path: &str) -> Change {
    Change::modified(path)
}
