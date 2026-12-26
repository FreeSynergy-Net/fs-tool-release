//! Pattern: Arrange-Act-Assert (the whole run with an extra import list: the old index is a REAL git repo with history, the extra row is proven against
//! it, becomes a plain import, and the combine rule covers it: an extra row that is also attested is red).

mod support_crate;
mod support_origin;
mod support_releases;
mod support_run;

use std::collections::BTreeMap;
use std::path::Path;

use fs_tool_index_generator::{path_of, render_additions_file, sha256_hex, Additions, ExtraRow};
use fs_tool_index_github::{generate_index, RunError};
use support_crate::crate_bytes;
use support_origin::*;
use support_releases::*;
use support_run::*;

fn line(name: &str, vers: &str, cksum: &str) -> String {
    format!("{{\"name\":\"{name}\",\"vers\":\"{vers}\",\"deps\":[],\"features\":{{}},\"cksum\":\"{cksum}\",\"yanked\":false,\"links\":null}}\n")
}

fn head(dir: &Path) -> String {
    let out = std::process::Command::new(GIT)
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// The old index as a git repo: commit `source` holds the FIRST crate (the import list names it), commit `middle` the others (the extra rows). The folder is
/// then checked out at `source`, like the nightly does: the files of the later commit are only in the history.
fn old_world(
    name: &str,
    crates: &[(&str, &str)],
) -> (std::path::PathBuf, String, String, Vec<String>) {
    let dir = scratch(name);
    git(&dir, &["init", "-q"]);
    std::fs::write(dir.join("config.json"), "{}\n").unwrap();
    let mut sums = Vec::new();
    let mut source = String::new();
    for (n, (crate_name, version)) in crates.iter().enumerate() {
        let bytes = crate_bytes(crate_name, version);
        let sum = sha256_hex(&bytes);
        let folder = dir.join("crates").join(crate_name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{crate_name}-{version}.crate")), &bytes).unwrap();
        let file = dir.join(path_of(crate_name));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, line(crate_name, version, &sum)).unwrap();
        sums.push(sum);
        if n == 0 {
            git(&dir, &["add", "-A"]);
            git(&dir, &["commit", "-q", "-m", "source"]);
            source = head(&dir);
        }
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "--allow-empty", "-m", "middle"]);
    let middle = head(&dir);
    git(&dir, &["checkout", "-q", "--detach", &source]);
    (dir, source, middle, sums)
}

/// The lists of a fake tool checkout for this old index: import = `fs-old` 0.3.0 only, extra rows as given.
fn lists_for(
    source: &str,
    middle: &str,
    old_sum: &str,
    extra: &[ExtraRow],
) -> Vec<(&'static str, String)> {
    let mut files = lists_files(old_sum);
    for (name, text) in &mut files {
        match *name {
            "crate-yanks.toml" => *text = format!("# source: fs-crates commit {source}\n\n"),
            "crate-import.toml" => {
                *text = format!("# source: fs-crates commit {source}\n\n[[import]]\nname = \"fs-old\"\nsha256 = \"{old_sum}\"\nversion = \"0.3.0\"\n");
            }
            "expected-additions.toml" => {
                *text = render_additions_file(&Additions {
                    source: source.into(),
                    freeze: middle.into(),
                    old_index: extra.to_vec(),
                    attested: Vec::new(),
                })
                .unwrap();
            }
            _ => {}
        }
    }
    files
}

fn extra_row(name: &str, version: &str, sum: &str, commit: &str) -> ExtraRow {
    ExtraRow {
        name: name.into(),
        version: version.into(),
        sha256: sum.into(),
        index_commit: commit.into(),
        reason: "old kernel line, not attested".into(),
    }
}

fn run_with(
    name: &str,
    crates: &[(&str, &str)],
    extra: impl Fn(&[String], &str) -> Vec<ExtraRow>,
) -> (Result<fs_tool_index_github::IndexRun, RunError>, Fake) {
    let (old, source, middle, sums) = old_world(name, crates);
    let rows = extra(&sums, &middle);
    let files = lists_for(&source, &middle, &sums[0], &rows);
    let (origin, clone) = origin_and_clone(
        &format!("{name}-tool"),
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
    let run = generate_index(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &BTreeMap::new(),
    );
    (run, fake)
}

#[test]
fn x1_a_proven_extra_row_is_generated_like_an_import() {
    let _serial = serial();
    let (run, _fake) = run_with(
        "extra-x1",
        &[("fs-old", "0.3.0"), ("fs-extra", "0.4.0")],
        |sums, middle| vec![extra_row("fs-extra", "0.4.0", &sums[1], middle)],
    );
    let run = run.expect("a run");
    assert!(run.report.red.is_empty(), "{:?}", run.report.red);
    assert!(
        run.report.files.contains_key(&path_of("fs-extra")),
        "{:?}",
        run.report.files.keys()
    );
    assert!(run.report.files.contains_key(&path_of("fs-old")));
}

#[test]
fn x2_an_extra_row_that_is_also_attested_is_red_in_the_whole_run() {
    let _serial = serial();
    // fs-lib-a 0.1.0 is released and attested by the fake gh; the extra list names the same version
    let (run, _fake) = run_with(
        "extra-x2",
        &[("fs-old", "0.3.0"), ("fs-lib-a", "0.1.0")],
        |sums, middle| vec![extra_row("fs-lib-a", "0.1.0", &sums[1], middle)],
    );
    let run = run.expect("a run");
    assert!(
        run.report
            .red
            .get("fs-lib-a 0.1.0")
            .is_some_and(|why| why.contains("both")),
        "{:?}",
        run.report.red
    );
}

#[test]
fn x3_a_wrong_checksum_stops_the_run_red_and_names_the_row() {
    let _serial = serial();
    let (run, _fake) = run_with(
        "extra-x3",
        &[("fs-old", "0.3.0"), ("fs-extra", "0.4.0")],
        |_, middle| vec![extra_row("fs-extra", "0.4.0", &"0".repeat(64), middle)],
    );
    match run {
        Err(RunError::Red(why)) => assert!(
            why.contains("fs-extra 0.4.0") && why.contains("checksum"),
            "{why}"
        ),
        other => panic!("expected a red stop, got {:?}", other.map(|r| r.report.red)),
    }
}

#[test]
fn x4_an_extra_row_that_is_also_in_the_import_list_stops_the_run_red() {
    let _serial = serial();
    let (run, _fake) = run_with("extra-x4", &[("fs-old", "0.3.0")], |sums, middle| {
        vec![extra_row("fs-old", "0.3.0", &sums[0], middle)]
    });
    match run {
        Err(RunError::Red(why)) => assert!(why.contains("import list"), "{why}"),
        other => panic!("expected a red stop, got {:?}", other.map(|r| r.report.red)),
    }
}
