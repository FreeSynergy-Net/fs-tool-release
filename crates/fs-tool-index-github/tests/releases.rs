mod support_releases;

use fs_tool_index_generator::sha256_hex;
use serde_json::json;
use support_releases::*;

#[test]
fn e4_01_a_good_release_comes_with_commit_time_run_and_bytes() {
    let _serial = serial();
    let got = good("rel-e4-01").run().expect("run");
    assert!(got.refusals.is_empty(), "{:?}", got.refusals);
    let [release] = got.releases.as_slice() else {
        panic!("{:?}", got.releases)
    };
    assert_eq!(
        (release.tag.as_str(), release.tag_commit.as_str()),
        ("v0.1.0", COMMIT)
    );
    assert_eq!(release.repo.id, 77);
    assert_eq!(release.attested_at, TIME);
    assert_eq!(release.assets[0].attested_at, TIME);
    let asset = &release.assets[0];
    assert_eq!(
        (
            asset.name.as_str(),
            asset.version.as_str(),
            asset.run_uri.as_str()
        ),
        ("fs-lib-a", "0.1.0", RUN)
    );
    assert_eq!(asset.sha256, sha256_hex(b"crate bytes 1"));
    assert!(got
        .downloads
        .0
        .contains_key(&("fs-lib-a".to_string(), "0.1.0".to_string())));
}

#[test]
fn e4_02_forks_and_archived_repos_get_nothing() {
    let _serial = serial();
    let fake = good("rel-e4-02");
    fake.org(&json!([
        repo("FreeSynergy-Net/f", true, false),
        repo("FreeSynergy-Net/a", false, true),
        repo(SLUG, false, false)
    ]));
    let got = fake.run().expect("run");
    assert_eq!(got.releases.len(), 1, "only the good repo gives a release");
    assert_eq!(got.refusals.len(), 2, "{:?}", got.refusals);
}

#[test]
fn e4_03_a_draft_and_a_tag_of_no_known_form_are_refused() {
    let _serial = serial();
    for (tag, draft, pre, needle) in [
        ("v0.1.0", true, false, "draft"),
        ("0.1.0", false, false, "not v<version>"),
    ] {
        let fake = good("rel-e4-03");
        fake.releases(
            SLUG,
            &json!([release(
                tag,
                draft,
                pre,
                &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
            )]),
        );
        refused(&fake, needle);
    }
}

#[test]
fn e4_04_a_lightweight_tag_is_refused() {
    let _serial = serial();
    let fake = good("rel-e4-04");
    fake.tag(SLUG, "v0.1.0", "commit", "ahead");
    refused(&fake, "not annotated");
}

#[test]
fn e4_05_only_ahead_or_identical_means_the_commit_is_on_main() {
    let _serial = serial();
    for (status, ok) in [
        ("ahead", true),
        ("identical", true),
        ("behind", false),
        ("diverged", false),
    ] {
        let fake = good("rel-e4-05");
        fake.tag(SLUG, "v0.1.0", "tag", status);
        let got = fake.run().expect("run");
        assert_eq!(
            got.releases.len(),
            usize::from(ok),
            "{status}: {:?}",
            got.refusals
        );
        if !ok {
            assert!(
                got.refusals.iter().any(|r| r.what.contains("not on main")),
                "{status}"
            );
        }
    }
}

#[test]
fn e4_06_an_asset_that_is_not_crate_dash_tag_version_is_refused() {
    let _serial = serial();
    for file in ["fs-lib-a-0.2.0.crate", "fs lib-0.1.0.crate", "-0.1.0.crate"] {
        let fake = good("rel-e4-06");
        fake.releases(
            SLUG,
            &json!([release(
                "v0.1.0",
                false,
                false,
                &json!([asset_entry(5, file, 12)])
            )]),
        );
        refused(&fake, "not <crate>-0.1.0.crate");
    }
}

#[test]
fn e4_07_an_oversize_asset_and_an_asset_without_size_are_refused_before_a_download() {
    let _serial = serial();
    let fake = good("rel-e4-07");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 11 * 1024 * 1024)])
        )]),
    );
    refused(&fake, "over the cap");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([{"id": 5, "name": "fs-lib-a-0.1.0.crate"}])
        )]),
    );
    refused(&fake, "over the cap");
}

#[test]
fn e4_08_a_release_without_crate_assets_is_ignored_quietly() {
    let _serial = serial();
    let fake = good("rel-e4-08");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([asset_entry(9, "tool-linux.tar.gz", 5)])
        )]),
    );
    let got = fake.run().expect("run");
    assert!(
        got.releases.is_empty() && got.refusals.is_empty(),
        "{:?}",
        got.refusals
    );
}
