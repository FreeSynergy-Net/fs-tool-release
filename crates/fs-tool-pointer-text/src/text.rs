//! Pattern: Template Method (the text of one pointer member; the ONE definition, written by `--write`, compared by the gate).

use std::fmt::Write as _;

use crate::map::{Pair, PointerData};

/// The header every generated file carries.
pub const HEADER: &str = "generated - do not edit";

fn snake(name: &str) -> String {
    name.replace('-', "_")
}

/// The files of the member of `pair`, as (path inside the member folder, text). `new_dir` = folder of the new crate relative to the workspace root (empty = the root),
/// `members_dir` is the data folder of the members (its depth gives the `../` of the path dependency), `features` = the features of the new crate (forwarded, so a dependent
/// with `features = [...]` keeps working).
#[must_use]
pub fn expected(
    pair: &Pair,
    data: &PointerData,
    version: &str,
    new_dir: &str,
    features: &[String],
) -> Vec<(&'static str, String)> {
    let (old, new) = (&pair.old, &pair.new);
    let up = "../".repeat(data.members_dir.split('/').count() + 1);
    let path = format!("{up}{new_dir}").trim_end_matches('/').to_string();
    let repository = data.repository.replace("{repo}", &pair.repo);
    let mut feats = String::new();
    if !features.is_empty() {
        feats.push_str("\n[features]\n");
        for f in features {
            let _ = writeln!(feats, "{f} = [\"{new}/{f}\"]");
        }
    }
    let cargo = format!(
        "# {HEADER}. Written by `fs-release check-pointers --write` from data/rename-stage2-map.toml; removed again when the old name is retired.\n\
[package]\nname = \"{old}\"\nversion.workspace = true\nedition = \"{}\"\nlicense = \"{}\"\n\
description = \"Moved to {new}. This crate only re-exports it; switch your dependency to {new}.\"\n\
readme = \"README.md\"\nrepository = \"{repository}\"\npublish = [\"{}\"]\n\n\
[dependencies]\n{new} = {{ path = \"{path}\", version = \"{version}\", registry = \"{}\" }}\n{feats}",
        data.edition, data.license, data.registry, data.registry
    );
    let lib = format!(
        "//! {HEADER}. Pattern: Strangler Fig - the old name stays a thin pointer until every user has switched.\n\
//! Moved to `{new}`. This crate only re-exports it.\n#![forbid(unsafe_code)]\n\npub use {}::*;\n",
        snake(new)
    );
    let readme = format!(
        "<!-- {HEADER} -->\n# {old}\n\nMoved to `{new}`. This crate is a generated pointer that re-exports it; change your dependency to `{new}`.\n"
    );
    vec![
        ("Cargo.toml", cargo),
        ("src/lib.rs", lib),
        ("README.md", readme),
    ]
}
