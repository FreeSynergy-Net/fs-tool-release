//! Pattern: Arrange-Act-Assert (the guards of the whole run: a changed or a vanished deployed row is red and writes nothing, the folder appears whole, the
//! refusals are named and printable).

mod support_crate;
mod support_origin;
mod support_releases;
mod support_run;

use std::collections::BTreeMap;

use fs_tool_index_generator::{path_of, sha256_hex};
use support_crate::crate_bytes;
use support_origin::*;
use support_releases::*;
use support_run::*;

#[test]
fn r3_a_changed_checksum_of_a_version_of_the_old_index_is_red_and_nothing_is_written() {
    let _serial = serial();
    let (origin, clone, fake, out) = world(
        "run-r3",
        "0000000000000000000000000000000000000000000000000000000000000000",
    );
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-run-r3");
    let err = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        None,
    )
    .expect_err("a changed deployed row is red");
    assert!(err.to_string().contains("RED, nothing written"), "{err}");
    assert!(!out.exists(), "nothing is written");
}

#[test]
fn r4_an_unchanged_checksum_passes_and_the_folder_appears_whole() {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world("run-r4", &sha);
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-run-r4");
    let written = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        None,
    )
    .expect("a green run");
    assert_eq!(
        written.files, 5,
        "two crate files, config.json, crates-class.tsv and MANIFEST.sha256"
    );
    assert_eq!(
        fs_tool_index_github::verify_manifest(&out),
        Ok(4),
        "the list names the four other files"
    );
    let config = std::fs::read_to_string(out.join("config.json")).expect("config.json");
    assert_eq!(
        config,
        "{\"dl\":\"https://repository.freesynergy.net/crates/crates/{crate}/{crate}-{version}.crate\"}
"
    );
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
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-run-r6");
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
        None,
    )
    .expect_err("a vanished row is red");
    assert!(
        err.to_string().contains("fs-gone 9.9.9") && err.to_string().contains("missing"),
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
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-run-r7");
    let written = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        None,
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
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-run-r8");
    let written = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        None,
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

#[test]
fn r9_a_failing_gh_is_could_not_ask_and_a_red_run_is_red() {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world("run-r9", &sha);
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-run-r9");
    // no fixture for the org listing: the fake gh fails like an unreachable API or a rate limit
    std::fs::remove_file(
        fake.dir
            .join("api")
            .join(key("orgs/FreeSynergy-Net/repos?per_page=100&type=all")),
    )
    .expect("rm");
    let err = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        None,
    )
    .expect_err("no answer");
    assert!(
        matches!(err, fs_tool_index_github::RunError::CouldNotAsk(_)),
        "{err}"
    );
    assert_eq!(err.word(), "could-not-ask");
    assert!(!out.exists());
    // a non-empty output folder is red, not could-not-ask
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(out.join("x"), "x").expect("x");
    let red = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        None,
    )
    .expect_err("red");
    assert_eq!(red.word(), "red");
}

#[test]
fn r11_locks_that_name_no_version_are_red_and_nothing_is_written() {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world("run-r11", &sha);
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-run-r11");
    let err = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        Some(&fs_tool_index_generator::Locked::default()),
    )
    .expect_err("no lock was read");
    assert!(err.to_string().contains("no lock was read"), "{err}");
    assert!(!out.exists(), "nothing is written");
}

#[test]
fn r12_a_run_with_locks_writes_the_folder_and_counts_what_it_left_out() {
    let _serial = serial();
    let sha = sha256_hex(&crate_bytes("fs-lib-a", "0.1.0"));
    let (origin, clone, fake, out) = world("run-r12", &sha);
    let old = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("run-old-run-r12");
    let mut locked = fs_tool_index_generator::Locked::default();
    locked
        .add_lock("[[package]]\nname = \"fs-lib-a\"\nversion = \"0.1.0\"\n")
        .expect("a lock");
    let written = fs_tool_index_github::generate_to_folder(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &out,
        Some(&locked),
    )
    .expect("a green run");
    assert_eq!(
        written.dropped, 0,
        "every crate has one version: the newest of its series stays"
    );
    assert_eq!(written.files, 5);
    let class = std::fs::read_to_string(out.join("crates-class.tsv")).expect("the class file");
    assert!(class.lines().all(|l| l.split('\t').count() == 5), "{class}");
    assert!(
        class.contains("#1111111111111111111111111111111111111111"),
        "the signer commit of the fake gh: {class}"
    );
    assert!(
        class
            .lines()
            .any(|l| l.starts_with("fs-lib-a\t0.1.0\tattested\t")),
        "{class}"
    );
    assert!(
        class
            .lines()
            .any(|l| l.starts_with("fs-old\t") && l.contains("\timported\t")),
        "{class}"
    );
    assert!(
        written.import_triples.contains("name = \"fs-old\""),
        "{}",
        written.import_triples
    );
    assert!(!written.import_triples.contains("fs-lib-a"));
    assert!(out.join(path_of("fs-lib-a")).is_file());
}
