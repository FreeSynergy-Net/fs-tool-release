//! Pattern: Arrange-Act-Assert (the shipped set is read before the attestation: a version whose attestation failed is still shipped, and a
//! higher attested version above it makes the run red through `version_gaps`).

mod support_releases;

use std::collections::BTreeMap;

use fs_tool_index_generator::{version_gaps, Lists, Report, Row};
use serde_json::json;
use support_releases::*;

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

#[test]
fn s1_a_failed_attestation_of_0_1_0_still_counts_as_shipped_below_an_attested_0_2_0() {
    let _serial = serial();
    let fake = Fake::new("rel-s1");
    fake.org(&json!([repo(SLUG, false, false)]));
    fake.releases(
        SLUG,
        &json!([
            release(
                "v0.1.0",
                false,
                false,
                &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
            ),
            release(
                "v0.2.0",
                false,
                false,
                &json!([asset_entry(6, "fs-lib-a-0.2.0.crate", 12)])
            )
        ]),
    );
    fake.tag(SLUG, "v0.1.0", "tag", "ahead");
    fake.tag(SLUG, "v0.2.0", "tag", "ahead");
    // 0.1.0 has its bytes but NO attestation (refused); 0.2.0 is attested
    fake.put(&format!("repos/{SLUG}/releases/assets/5"), "crate bytes 1");
    fake.asset(SLUG, 6, "fs-lib-a-0.2.0.crate", "crate bytes 2", 12);
    let got = fake.run().expect("run");
    // only the attested release is in `releases`: that is why the shipped set may not be read from it
    assert_eq!(got.releases.len(), 1, "{:?}", got.releases);
    assert!(
        got.shipped
            .contains(&("fs-lib-a".to_owned(), "0.1.0".to_owned())),
        "{:?}",
        got.shipped
    );
    let mut report = Report::default();
    report
        .rows
        .entry("fs-lib-a".into())
        .or_default()
        .push(row("fs-lib-a", "0.2.0"));
    let gaps = version_gaps(&got.shipped, &Lists::default(), &report);
    let key = ("fs-lib-a".to_owned(), "0.1.0".to_owned());
    assert!(gaps[&key].contains("0.2.0"), "{gaps:?}");
}

#[test]
fn s2_a_draft_release_is_no_shipment() {
    let _serial = serial();
    let fake = good("rel-s2");
    fake.releases(
        SLUG,
        &json!([
            release(
                "v0.1.0",
                false,
                false,
                &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
            ),
            release(
                "v0.2.0",
                true,
                false,
                &json!([asset_entry(6, "fs-lib-a-0.2.0.crate", 12)])
            )
        ]),
    );
    let got = fake.run().expect("run");
    assert_eq!(
        got.shipped,
        vec![("fs-lib-a".to_owned(), "0.1.0".to_owned())]
    );
}

#[test]
fn s3_a_tag_that_is_not_on_main_still_counts_as_shipped_below_a_higher_row() {
    let _serial = serial();
    let fake = good("rel-s3");
    // 0.1.0 is refused at "not on main"; it is still what the tag shipped
    fake.tag(SLUG, "v0.1.0", "tag", "diverged");
    let got = fake.run().expect("run");
    assert!(got.releases.is_empty(), "{:?}", got.releases);
    assert!(
        got.shipped
            .contains(&("fs-lib-a".to_owned(), "0.1.0".to_owned())),
        "{:?}",
        got.shipped
    );
    let mut report = Report::default();
    report
        .rows
        .entry("fs-lib-a".into())
        .or_default()
        .push(row("fs-lib-a", "0.2.0"));
    let gaps = version_gaps(&got.shipped, &Lists::default(), &report);
    let key = ("fs-lib-a".to_owned(), "0.1.0".to_owned());
    assert!(gaps[&key].contains("0.2.0"), "{gaps:?}");
}

#[test]
fn s4_a_tag_refused_at_its_commit_still_counts_as_shipped() {
    let _serial = serial();
    let fake = good("rel-s4");
    // a lightweight tag is refused before the commit is read; the crate it listed is still shipped
    fake.tag(SLUG, "v0.1.0", "commit", "ahead");
    let got = fake.run().expect("run");
    assert!(got.releases.is_empty(), "{:?}", got.releases);
    assert!(
        got.shipped
            .contains(&("fs-lib-a".to_owned(), "0.1.0".to_owned())),
        "{:?}",
        got.shipped
    );
}
