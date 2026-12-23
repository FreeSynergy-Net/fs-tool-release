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

/// The old-index folder of ONE test (`run-old-<test>`): nextest runs every test in its own process, so tests must never share a folder.
fn old_dir(test: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("run-old-{test}"))
}

fn old_index(test: &str, name: &str, version: &str) -> (std::path::PathBuf, String) {
    let dir = old_dir(test);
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

fn old_row_file(old: &std::path::Path, cksum: &str) {
    let dir = old.join("fs/-l");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("fs-lib-a"),
        format!("{{\"name\":\"fs-lib-a\",\"vers\":\"0.1.0\",\"deps\":[],\"cksum\":\"{cksum}\",\"features\":{{}},\"yanked\":false}}\n"),
    )
    .expect("old row");
}

fn lists_files(import_sha: &str) -> Vec<(&'static str, String)> {
    lists(import_sha)
}

fn world(
    name: &str,
    old_cksum: &str,
) -> (
    std::path::PathBuf,
    std::path::PathBuf,
    Fake,
    std::path::PathBuf,
) {
    let (old, import_sha) = old_index(name, "fs-old", "0.3.0");
    old_row_file(&old, old_cksum);
    let files = lists_files(&import_sha);
    let (origin, clone) = origin_and_clone(
        name,
        &files
            .iter()
            .map(|(n, t)| (*n, t.as_str()))
            .collect::<Vec<_>>(),
    );
    let fake = good(&format!("rel-{name}"));
    fake.asset(
        SLUG,
        5,
        "fs-lib-a-0.1.0.crate",
        crate_bytes("fs-lib-a", "0.1.0"),
        11,
    );
    let out = fake.dir.join("out");
    (origin, clone, fake, out)
}

#[test]
fn r3_a_changed_checksum_of_a_version_of_the_old_index_is_red_and_nothing_is_written() {
    let _serial = serial();
    let (origin, clone, fake, out) = world(
        "run-r3",
        "0000000000000000000000000000000000000000000000000000000000000000",
    );
    let old = old_dir("run-r3");
    let err = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
    )
    .expect_err("a changed deployed row is red");
    assert!(err.contains("RED, nothing written"), "{err}");
    assert!(!out.exists(), "nothing is written");
}

#[test]
fn r4_an_unchanged_checksum_passes_and_the_folder_appears_whole() {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world("run-r4", &sha);
    let old = old_dir("run-r4");
    let written = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
    )
    .expect("a green run");
    assert_eq!(written.files, 2);
    assert!(out.join(path_of("fs-old")).is_file() && out.join(path_of("fs-lib-a")).is_file());
    assert!(!out.with_file_name(".out.writing").exists());
}

#[test]
fn r5_a_write_that_fails_midway_leaves_neither_the_folder_nor_a_temp_folder() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-r5");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let out = dir.join("out");
    let mut files = BTreeMap::new();
    files.insert("a-file".to_string(), "x".to_string());
    files.insert("a-file/under".to_string(), "y".to_string()); // a file cannot also be a folder
    assert!(fs_tool_index_github::write_files(&out, &files).is_err());
    assert!(!out.exists());
    assert!(!dir.join(".out.writing").exists());
}

#[test]
fn r6_a_deployed_version_that_the_run_does_not_produce_is_red_and_nothing_is_written() {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world("run-r6", &sha);
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-fs-old-0.3.0");
    // the deployed index also holds a version that neither the import list nor any release brings back
    let dir = old.join("fs/-g");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("fs-gone"),
        "{\"name\":\"fs-gone\",\"vers\":\"9.9.9\",\"deps\":[],\"cksum\":\"aa\",\"features\":{},\"yanked\":false}\n",
    )
    .expect("row");
    let err = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
    )
    .expect_err("a vanished row is red");
    assert!(
        err.contains("fs-gone 9.9.9") && err.contains("missing"),
        "{err}"
    );
    assert!(!out.exists());
}

#[test]
fn r7_the_refusals_are_named_in_the_summary() {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world("run-r7", &sha);
    // a second release with a tag of no known form is refused by the collection
    fake.releases(
        SLUG,
        &serde_json::json!([
            release(
                "v0.1.0",
                false,
                false,
                &serde_json::json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
            ),
            release(
                "nightly",
                false,
                false,
                &serde_json::json!([asset_entry(6, "fs-lib-a-9.9.9.crate", 12)])
            )
        ]),
    );
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-fs-old-0.3.0");
    let written = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
    )
    .expect("green");
    assert_eq!(written.refused, 1);
    assert!(
        written
            .reasons
            .iter()
            .any(|r| r.contains("nightly") && r.contains("not v<version>")),
        "{:?}",
        written.reasons
    );
}

#[test]
fn r8_a_control_character_of_a_github_tag_is_not_printed() {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world("run-r8", &sha);
    fake.releases(
        SLUG,
        &serde_json::json!([
            release(
                "v0.1.0",
                false,
                false,
                &serde_json::json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
            ),
            release(
                "\u{1b}[31mred\n",
                false,
                false,
                &serde_json::json!([asset_entry(6, "fs-lib-a-9.9.9.crate", 12)])
            )
        ]),
    );
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-fs-old-0.3.0");
    let written = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
    )
    .expect("green");
    assert_eq!(written.reasons.len(), 1);
    assert!(
        written
            .reasons
            .iter()
            .all(|r| !r.chars().any(char::is_control)),
        "{:?}",
        written.reasons
    );
    assert!(
        written.reasons[0].contains("?[31mred?"),
        "{:?}",
        written.reasons
    );
}
