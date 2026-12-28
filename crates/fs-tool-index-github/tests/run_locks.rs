//! Pattern: Arrange-Act-Assert (a run with locks: a keep set that names nothing is red and writes nothing; with locks the folder appears whole, holds the class
//! file and counts what it left out).

mod support_crate;
mod support_origin;
mod support_releases;
mod support_run;

use fs_tool_index_generator::{path_of, sha256_hex};
use support_crate::crate_bytes;
use support_origin::*;
use support_releases::*;
use support_run::*;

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
        Some(&fs_tool_index_github::Pruning::new(
            fs_tool_index_generator::Locked::default(),
        )),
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
        Some(&fs_tool_index_github::Pruning::new(locked)),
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
