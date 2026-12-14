//! The old-stock mechanism: listed failures are accepted, a new failure and a stale line are red, the list can be printed.

mod support;

use std::fs;

use fs_okf::cli::{run, Mode};
use support::{args, fixture};

/// A data folder of its own with the given old-stock list.
fn data_with_stock(stock: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    for entry in fs::read_dir(fixture("data")).expect("data") {
        let entry = entry.expect("entry");
        fs::copy(entry.path(), dir.path().join(entry.file_name())).expect("copy");
    }
    fs::write(dir.path().join("okf-old-stock.tsv"), stock).expect("stock");
    dir
}

#[test]
fn listed_old_stock_is_accepted() {
    let data = data_with_stock(
        "# old\nrules/language.md\tpublic-text-roles\nrules/language.md\tpublic-text-slots\n",
    );
    let o = run(&args("bad-roles", data.path(), Mode::Check));
    assert_eq!((o.lines, o.code), (Vec::new(), 0));
}

#[test]
fn a_new_failure_beside_the_old_stock_is_red() {
    let data = data_with_stock("rules/language.md\tpublic-text-roles\n");
    let o = run(&args("bad-paths", data.path(), Mode::Check));
    assert_eq!(o.code, 1);
    assert!(
        o.lines.iter().any(|l| l.contains("public-text-paths")),
        "{:?}",
        o.lines
    );
    assert!(
        o.lines
            .iter()
            .any(|l| l.contains("old-stock: rule `public-text-roles` no longer fails")),
        "{:?}",
        o.lines
    );
}

#[test]
fn a_stock_line_that_no_longer_fails_is_red() {
    let data = data_with_stock("rules/language.md\tpublic-text-roles\n");
    let o = run(&args("good", data.path(), Mode::Check));
    assert_eq!(o.code, 1);
    assert_eq!(o.lines.len(), 1);
    assert!(
        o.lines[0].starts_with("rules/language.md: old-stock:"),
        "{:?}",
        o.lines
    );
}

#[test]
fn list_old_stock_prints_the_list_and_write_old_stock_prints_what_is_needed() {
    let data = data_with_stock("b.md\tx\n# c\na.md\ty\n");
    let listed = run(&args("good", data.path(), Mode::ListOldStock));
    assert_eq!(
        listed.lines,
        vec!["a.md\ty".to_string(), "b.md\tx".to_string()]
    );
    let written = run(&args("bad-roles", data.path(), Mode::WriteOldStock));
    assert_eq!(
        written.lines,
        vec![
            "rules/language.md\tpublic-text-roles".to_string(),
            "rules/language.md\tpublic-text-slots".to_string()
        ]
    );
    assert_eq!(written.code, 0);
}
