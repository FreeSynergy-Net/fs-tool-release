//! Pattern: Arrange-Act-Assert (the facade `generate_index` over a fake `gh`, a real git origin with the lists and a folder of old crate files:
//! an attested crate and an imported old crate end up in one report, a crate in both sources is red).

mod support_crate;
mod support_origin;
mod support_releases;

use std::collections::BTreeMap;

use fs_tool_index_generator::{path_of, sha256_hex};
use fs_tool_index_github::generate_index;
use support_crate::crate_bytes;
use support_origin::*;
use support_releases::*;

const OLD_COMMIT: &str = "eab685cd24414fc1c390af941019cb4df5279b08";

/// The lists: the fake `gh` signs with `SIGNER_SHA` (tag v0.0.19); `fs-old` 0.3.0 is the one import, with the digest of its crate file.
fn lists(import_sha: &str) -> Vec<(&'static str, String)> {
    vec![
        ("accepted-release-workflows.toml", format!("changed_by = \"rows\"\n[[workflow]]\ntag = \"v0.0.19\"\nsha = \"{SIGNER_SHA}\"\n")),
        ("crate-owners-pinned.toml", "changed_by = \"rows\"\n".into()),
        ("crate-owner-transfers.toml", "changed_by = \"rows\"\n".into()),
        ("crate-skip.toml", "changed_by = \"rows\"\n".into()),
        ("allowed-registries.toml", "changed_by = \"rows\"\n".into()),
        ("security-list.toml", "[[approval.prefix]]\nname = \"fs-signing-\"\nreason = \"signing\"\n".into()),
        ("crate-yanks.toml", format!("# source: fs-crates commit {OLD_COMMIT}\n\n")),
        ("crate-import.toml", format!("# source: fs-crates commit {OLD_COMMIT}\n\n[[import]]\nname = \"fs-old\"\nsha256 = \"{import_sha}\"\nversion = \"0.3.0\"\n")),
    ]
}

fn old_index(name: &str, version: &str) -> (std::path::PathBuf, String) {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("run-old-{name}-{version}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("crates").join(name)).expect("mkdir");
    let bytes = crate_bytes(name, version);
    std::fs::write(
        dir.join("crates")
            .join(name)
            .join(format!("{name}-{version}.crate")),
        &bytes,
    )
    .expect("crate file");
    (dir, sha256_hex(&bytes))
}

#[test]
fn r1_an_attested_crate_and_an_imported_old_crate_are_one_report() {
    let _serial = serial();
    let (old, import_sha) = old_index("fs-old", "0.3.0");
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
    let (old, import_sha) = old_index("fs-lib-a", "0.1.0");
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
