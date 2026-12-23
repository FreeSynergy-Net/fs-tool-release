//! Pattern: none (test). The hidden alias table of the English-names bundle (step 3): every old workflow name points to an existing new file; `read` accepts the old name.
//! Removable after one release together with `data/workflow-aliases.tsv`.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;
use support::workflows::{read, root};

#[test]
fn every_alias_points_to_an_existing_file_and_no_old_name_is_a_file_any_more() {
    let table = fs::read_to_string(root().join("data/workflow-aliases.tsv")).unwrap();
    let mut n = 0;
    for (old, new) in table
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
    {
        let ext = |n: &str| {
            if n.contains('.') {
                n.to_string()
            } else if root().join("workflows").join(format!("{n}.toml")).is_file() {
                format!("{n}.toml")
            } else {
                format!("{n}.yaml")
            }
        };
        let (old_f, new_f) = (ext(old), ext(new));
        assert!(
            root().join("workflows").join(&new_f).is_file(),
            "alias target {new_f} is missing"
        );
        assert!(
            !root().join("workflows").join(&old_f).exists(),
            "{old_f} still exists"
        );
        n += 1;
    }
    assert!(n >= 49, "alias table too short: {n}");
    assert_eq!(read("bauplan"), read("program-sheet"));
}
