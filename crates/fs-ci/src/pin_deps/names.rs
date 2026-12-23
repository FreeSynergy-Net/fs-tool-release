//! Pattern: Specification (the retired crate names `pin-deps` renames, and the old Rust paths it lists).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The retired crate names of the name wave (old to new): the data of the gate `crate-names`, the same file.
const RETIRED: &str = include_str!("../../../../data/retired-crate-names.tsv");
/// The new names of that file that are live in the registry (the owner adds one with its first release).
const LIVE_NEW_NAMES: &str = include_str!("../../../../data/pin-deps-new-names.txt");

/// Old name -> new name, only for the pairs whose new name is live.
pub(super) fn retired_names() -> BTreeMap<String, String> {
    let live: Vec<&str> = LIVE_NEW_NAMES
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    fs_tool_pointer_text::RetiredNames::parse(RETIRED)
        .map_or_else(
            |_| BTreeMap::new(),
            fs_tool_pointer_text::RetiredNames::into_rows,
        )
        .into_iter()
        .filter(|(_, new)| live.contains(&new.as_str()))
        .collect()
}

/// Prints every Rust line below `dir` that still uses the renamed crate by its old path (`fs_types::`, `use fs_types`): the owner renames them, this command does not touch code.
pub(super) fn report_uses(dir: &Path, old: &str) {
    let ident = old.replace('-', "_");
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if name != "target" && !name.starts_with('.') {
                    stack.push(p);
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                let text = fs::read_to_string(&p).unwrap_or_default();
                for (n, l) in text.lines().enumerate() {
                    let hit = l
                        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .any(|w| w == ident);
                    if hit {
                        println!(
                            "{}:{}: still uses `{ident}` (rename the path by hand)",
                            p.display(),
                            n + 1
                        );
                    }
                }
            }
        }
    }
}
