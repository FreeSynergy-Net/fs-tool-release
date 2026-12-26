//! Pattern: Arrange-Act-Assert (the 28.12. data head as a run: a FAKE tag set of the five starter dependency groups, each repository with its release `v0.1.0`
//! and the `.crate` files of its crates; the whole generate over it with the attested entries of the expected-additions list; then the nightly compare).

mod support_crate;
mod support_origin;
mod support_releases;
mod support_run;

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    compare_expecting, path_of, render_additions_file, sha256_hex, Additions, AttestedRow, Expected,
};
use fs_tool_index_github::{generate_index, RunError};
use serde_json::json;
use support_crate::crate_bytes;
use support_origin::*;
use support_releases::*;
use support_run::*;

/// The five groups: repository and the publishable crates of its tag (names as in the tagged manifests, see c5/make-crate-sources.py).
const GROUPS: [(&str, &[&str]); 5] = [
    (
        "fs-core-engine",
        &["fs-core-engine-contract", "fs-core-engine-kit"],
    ),
    (
        "fs-core-compositor",
        &[
            "fs-core-compositor-contract",
            "fs-core-compositor-kit",
            "fs-core-compositor-sources",
            "fs-core-compositor",
        ],
    ),
    (
        "fs-core-connector",
        &["fs-core-connector", "fs-core-contract", "fs-core-os"],
    ),
    (
        "fs-core-format",
        &[
            "fs-core-format",
            "fs-core-format-target",
            "fs-core-format-command-line",
            "fs-core-format-html",
        ],
    ),
    ("fs-core-module", &["fs-core-module"]),
];

fn git_head(dir: &std::path::Path) -> String {
    let out = std::process::Command::new(GIT)
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn old_world(name: &str) -> (std::path::PathBuf, String, String) {
    let dir = scratch(name);
    git(&dir, &["init", "-q"]);
    std::fs::write(dir.join("config.json"), "{}\n").unwrap();
    let bytes = crate_bytes("fs-old", "0.3.0");
    let sum = sha256_hex(&bytes);
    let folder = dir.join("crates").join("fs-old");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("fs-old-0.3.0.crate"), &bytes).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "source"]);
    (dir.clone(), git_head(&dir), sum)
}

fn attested_rows() -> Vec<AttestedRow> {
    let mut rows = Vec::new();
    for (repo, crates) in GROUPS {
        for name in crates {
            rows.push(AttestedRow {
                name: (*name).into(),
                version: "0.1.0".into(),
                sha256: sha256_hex(&crate_bytes(name, "0.1.0")),
                repo: format!("FreeSynergy-Net/{repo}"),
                tag: "v0.1.0".into(),
                sha: support_releases::COMMIT.into(),
            });
        }
    }
    rows.sort();
    rows
}

/// The world: the old index at `source` (one import), the five repositories with their releases, the tool lists with the given attested rows.
fn run_groups(
    name: &str,
    rows: impl Fn(Vec<AttestedRow>) -> Vec<AttestedRow>,
) -> (
    Result<fs_tool_index_github::IndexRun, RunError>,
    Vec<AttestedRow>,
) {
    let (old, source, sum) = old_world(name);
    let listed = rows(attested_rows());
    let mut files = lists_files(&sum);
    for (file, text) in &mut files {
        match *file {
            "crate-yanks.toml" => *text = format!("# source: fs-crates commit {source}\n\n"),
            "crate-import.toml" => {
                *text = format!("# source: fs-crates commit {source}\n\n[[import]]\nname = \"fs-old\"\nsha256 = \"{sum}\"\nversion = \"0.3.0\"\n");
            }
            "expected-additions.toml" => {
                *text = render_additions_file(&Additions {
                    source: source.clone(),
                    freeze: source.clone(),
                    old_index: Vec::new(),
                    attested: listed.clone(),
                })
                .unwrap();
            }
            _ => {}
        }
    }
    let (origin, clone) = origin_and_clone(
        &format!("{name}-tool"),
        &files
            .iter()
            .map(|(n, t)| (*n, t.as_str()))
            .collect::<Vec<_>>(),
    );
    let fake = Fake::new(&format!("rel-{name}"));
    let slugs: Vec<String> = GROUPS
        .iter()
        .map(|(r, _)| format!("FreeSynergy-Net/{r}"))
        .collect();
    fake.org(&json!(slugs
        .iter()
        .map(|s| repo(s, false, false))
        .collect::<Vec<_>>()));
    let mut id = 100;
    for ((_, crates), slug) in GROUPS.iter().zip(&slugs) {
        let mut assets = Vec::new();
        for crate_name in *crates {
            let file = format!("{crate_name}-0.1.0.crate");
            assets.push(asset_entry(id, &file, 12));
            fake.asset(slug, id, &file, crate_bytes(crate_name, "0.1.0"), 11);
            id += 1;
        }
        fake.releases(
            slug,
            &json!([release("v0.1.0", false, false, &json!(assets))]),
        );
        fake.tag(slug, "v0.1.0", "tag", "ahead");
    }
    let run = generate_index(
        &reader(&origin, &clone),
        &fake.gh(),
        &fake.dir.join("scratch"),
        &old,
        &BTreeMap::new(),
    );
    (run, listed)
}

#[test]
fn g1_every_crate_of_the_five_groups_is_generated_and_compare_expects_exactly_them() {
    let _serial = serial();
    let (run, listed) = run_groups("groups-g1", |rows| rows);
    let run = run.expect("a run");
    assert!(run.report.red.is_empty(), "{:?}", run.report.red);
    for (_, crates) in GROUPS {
        for name in crates {
            assert!(run.report.files.contains_key(&path_of(name)), "{name}");
        }
    }
    // the reference is the old index at the freeze: it holds only the import; every other row is a generated-only row the list must name
    let reference: BTreeMap<String, String> = run
        .report
        .files
        .iter()
        .filter(|(p, _)| **p == path_of("fs-old"))
        .map(|(p, t)| (p.clone(), t.clone()))
        .collect();
    let expected: Vec<Expected> = listed
        .iter()
        .map(|r| Expected {
            name: r.name.clone(),
            version: r.version.clone(),
            sha256: r.sha256.clone(),
        })
        .collect();
    let all = compare_expecting(&run.report.files, &reference, &expected);
    assert!(all.rows_equal(), "{:?}", all.differing_rows);
    assert_eq!(all.expected_rows, listed.len());
    // without the list every group is a differing row
    let none = compare_expecting(&run.report.files, &reference, &[]);
    assert_eq!(
        none.differing_rows.len(),
        listed.len(),
        "{:?}",
        none.differing_rows
    );
}

#[test]
fn g2_one_crate_missing_from_the_list_is_red_in_compare() {
    let _serial = serial();
    let (run, listed) = run_groups("groups-g2", |rows| rows);
    let run = run.expect("a run");
    let reference: BTreeMap<String, String> = run
        .report
        .files
        .iter()
        .filter(|(p, _)| **p == path_of("fs-old"))
        .map(|(p, t)| (p.clone(), t.clone()))
        .collect();
    let expected: Vec<Expected> = listed
        .iter()
        .filter(|r| r.name != "fs-core-os")
        .map(|r| Expected {
            name: r.name.clone(),
            version: r.version.clone(),
            sha256: r.sha256.clone(),
        })
        .collect();
    let got = compare_expecting(&run.report.files, &reference, &expected);
    assert!(!got.rows_equal());
    assert_eq!(
        got.differing_rows,
        vec![("fs-core-os".to_owned(), "0.1.0".to_owned())]
    );
}

#[test]
fn g3_an_entry_naming_another_repository_or_tag_commit_stops_the_run_red() {
    let _serial = serial();
    let (run, _) = run_groups("groups-g3a", |mut rows| {
        rows.iter_mut()
            .find(|r| r.name == "fs-core-module")
            .unwrap()
            .repo = "FreeSynergy-Net/fs-core-format".into();
        rows
    });
    match run {
        Err(RunError::Red(why)) => assert!(why.contains("fs-core-module 0.1.0"), "{why}"),
        other => panic!("expected a red stop, got {:?}", other.map(|r| r.report.red)),
    }
    let (run, _) = run_groups("groups-g3b", |mut rows| {
        rows.iter_mut()
            .find(|r| r.name == "fs-core-engine-kit")
            .unwrap()
            .sha = "4".repeat(40);
        rows
    });
    match run {
        Err(RunError::Red(why)) => assert!(why.contains("fs-core-engine-kit 0.1.0"), "{why}"),
        other => panic!("expected a red stop, got {:?}", other.map(|r| r.report.red)),
    }
}

#[test]
fn g4_a_wrong_checksum_in_an_attested_entry_stops_the_run_red() {
    let _serial = serial();
    let (run, _) = run_groups("groups-g4", |mut rows| {
        rows.iter_mut()
            .find(|r| r.name == "fs-core-format-html")
            .unwrap()
            .sha256 = "0".repeat(64);
        rows
    });
    match run {
        Err(RunError::Red(why)) => assert!(why.contains("fs-core-format-html 0.1.0"), "{why}"),
        other => panic!("expected a red stop, got {:?}", other.map(|r| r.report.red)),
    }
}
