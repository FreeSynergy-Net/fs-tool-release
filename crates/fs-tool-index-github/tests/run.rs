//! Pattern: Arrange-Act-Assert (the facade `generate_index` over a fake `gh`, a real git origin with the lists and a folder of old crate files:
//! an attested crate and an imported old crate end up in one report, a crate in both sources is red).

mod support_crate;
mod support_origin;
mod support_releases;
mod support_run;

use std::collections::BTreeMap;

use fs_tool_index_generator::path_of;
use fs_tool_index_github::generate_index;
use support_crate::crate_bytes;
use support_origin::*;
use support_releases::*;
use support_run::*;

#[test]
fn r1_an_attested_crate_and_an_imported_old_crate_are_one_report() {
    let _serial = serial();
    let (old, import_sha) = old_index("run-r1", "fs-old", "0.3.0");
    let files = lists(&import_sha);
    let (origin, clone) = origin_and_clone(
        "run-r1",
        &files
            .iter()
            .map(|(n, t)| (*n, t.as_str()))
            .collect::<Vec<_>>(),
    );
    let fake = good("rel-r1");
    fake.asset(
        SLUG,
        5,
        "fs-lib-a-0.1.0.crate",
        crate_bytes("fs-lib-a", "0.1.0"),
        11,
    );
    let run = generate_index(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &BTreeMap::new(),
    )
    .expect("a run");
    assert!(run.report.red.is_empty(), "{:?}", run.report.red);
    assert!(run.refusals.is_empty(), "{:?}", run.refusals);
    assert!(
        run.report.files.contains_key(&path_of("fs-lib-a")),
        "{:?}",
        run.report.files.keys()
    );
    assert!(
        run.report.files.contains_key(&path_of("fs-old")),
        "{:?}",
        run.report.files.keys()
    );
    assert_eq!(run.report.files.len(), 2);
}

#[test]
fn r2_a_version_that_is_imported_and_released_is_red() {
    let _serial = serial();
    // the import list names fs-lib-a 0.1.0, which the org also releases
    let (old, import_sha) = old_index("run-r2", "fs-lib-a", "0.1.0");
    let mut files = lists(&import_sha);
    files[7].1 = format!("# source: fs-crates commit {OLD_COMMIT}\n\n[[import]]\nname = \"fs-lib-a\"\nsha256 = \"{import_sha}\"\nversion = \"0.1.0\"\n");
    let (origin, clone) = origin_and_clone(
        "run-r2",
        &files
            .iter()
            .map(|(n, t)| (*n, t.as_str()))
            .collect::<Vec<_>>(),
    );
    let fake = good("rel-r2");
    fake.asset(
        SLUG,
        5,
        "fs-lib-a-0.1.0.crate",
        crate_bytes("fs-lib-a", "0.1.0"),
        11,
    );
    let run = generate_index(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &BTreeMap::new(),
    )
    .expect("a run");
    assert!(
        run.report
            .red
            .get("fs-lib-a 0.1.0")
            .is_some_and(|why| why.contains("both")),
        "{:?}",
        run.report.red
    );
}
