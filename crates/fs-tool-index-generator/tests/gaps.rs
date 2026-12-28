//! Pattern: Arrange-Act-Assert (a version may not be missing below a version that is in the index: registry 0.2.0 before 0.3.0).

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    version_gaps, Asset, ListedVersion, Lists, Release, RepoFacts, Report, Row,
};

fn row(name: &str, vers: &str) -> Row {
    Row {
        name: name.into(),
        vers: vers.into(),
        cksum: "aa".into(),
        yanked: false,
        deps: Vec::new(),
        features: BTreeMap::new(),
        features2: BTreeMap::new(),
        rust_version: None,
        links: None,
    }
}

fn release(tag: &str, version: &str) -> Release {
    Release {
        repo: RepoFacts {
            slug: "FreeSynergy-Net/fs-core-registry".into(),
            id: 1,
            fork: false,
            archived: false,
        },
        tag: tag.into(),
        tag_commit: "0".repeat(40),
        attested_at: 1,
        assets: vec![Asset {
            name: "fs-core-registry".into(),
            version: version.into(),
            sha256: "bb".into(),
            attested_at: 1,
            run_uri: "run".into(),
        }],
    }
}

fn report(rows: &[Row]) -> Report {
    let mut out = Report::default();
    for r in rows {
        out.rows.entry(r.name.clone()).or_default().push(r.clone());
    }
    out
}

#[test]
fn v1_a_missing_0_2_0_below_a_present_0_3_0_is_a_gap() {
    let releases = [release("v0.2.0", "0.2.0"), release("v0.3.0", "0.3.0")];
    // the index carries 0.1.0 (imported) and 0.3.0, but 0.2.0 got no row
    let rows = [
        row("fs-core-registry", "0.1.0"),
        row("fs-core-registry", "0.3.0"),
    ];
    let gaps = version_gaps(&releases, &Lists::default(), &report(&rows));
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    let key = ("fs-core-registry".to_owned(), "0.2.0".to_owned());
    assert!(gaps[&key].contains("0.3.0"), "{:?}", gaps[&key]);
}

#[test]
fn v2_versions_in_order_and_a_missing_newest_are_no_gap() {
    let releases = [release("v0.2.0", "0.2.0"), release("v0.3.0", "0.3.0")];
    let all = [
        row("fs-core-registry", "0.1.0"),
        row("fs-core-registry", "0.2.0"),
        row("fs-core-registry", "0.3.0"),
    ];
    assert!(version_gaps(&releases, &Lists::default(), &report(&all)).is_empty());
    // 0.3.0 has no row, but nothing higher has one: the newest missing is not a gap (it is simply not there yet)
    let up_to_two = [
        row("fs-core-registry", "0.1.0"),
        row("fs-core-registry", "0.2.0"),
    ];
    assert!(version_gaps(&releases, &Lists::default(), &report(&up_to_two)).is_empty());
}

#[test]
fn v3_a_version_in_the_skip_list_is_a_decision_and_not_a_gap() {
    let releases = [release("v0.2.0", "0.2.0"), release("v0.3.0", "0.3.0")];
    let rows = [
        row("fs-core-registry", "0.1.0"),
        row("fs-core-registry", "0.3.0"),
    ];
    let lists = Lists {
        skips: vec![ListedVersion {
            name: "fs-core-registry".into(),
            version: "0.2.0".into(),
            reason: "withdrawn by hand".into(),
        }],
        ..Lists::default()
    };
    assert!(version_gaps(&releases, &lists, &report(&rows)).is_empty());
}

#[test]
fn v4_a_shipped_version_that_is_no_semver_version_and_has_no_row_is_a_gap() {
    let releases = [release("vnext", "next")];
    let rows = [row("fs-core-registry", "0.1.0")];
    let gaps = version_gaps(&releases, &Lists::default(), &report(&rows));
    let key = ("fs-core-registry".to_owned(), "next".to_owned());
    assert!(gaps[&key].contains("semver"), "{gaps:?}");
    // a skip-list entry for it is still a decision
    let lists = Lists {
        skips: vec![ListedVersion {
            name: "fs-core-registry".into(),
            version: "next".into(),
            reason: "not a release".into(),
        }],
        ..Lists::default()
    };
    assert!(version_gaps(&releases, &lists, &report(&rows)).is_empty());
}
