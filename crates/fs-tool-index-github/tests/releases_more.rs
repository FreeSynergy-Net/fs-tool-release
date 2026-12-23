mod support_releases;

use serde_json::json;
use support_releases::*;

#[test]
fn e4_09_a_failing_api_call_fails_the_whole_run() {
    let _serial = serial();
    let fake = good("rel-e4-09");
    std::fs::remove_file(
        fake.dir
            .join("api")
            .join(key(&format!("repos/{SLUG}/compare/{COMMIT}...heads/main"))),
    )
    .expect("rm");
    let err = fake.run().expect_err("no partial index");
    assert!(err.contains("compare"), "{err}");
    let fake = Fake::new("rel-e4-09b");
    assert!(fake.run().is_err(), "no listing");
}

#[test]
fn e4_10_a_repo_outside_the_org_is_an_error() {
    let _serial = serial();
    let fake = Fake::new("rel-e4-10");
    for bad in [
        "Evil/fs-lib-a",
        "FreeSynergy-Net/..",
        "FreeSynergy-Net/a/b",
        "FreeSynergy-Net/a%2fb",
        "FreeSynergy-Net/",
    ] {
        fake.org(&json!([repo(bad, false, false)]));
        assert!(
            fake.run().expect_err("outside").contains("not a repo"),
            "{bad}"
        );
    }
}

#[test]
fn e4_11_a_release_with_two_crates_takes_the_earliest_time_and_one_run() {
    let _serial = serial();
    let fake = good("rel-e4-11");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([
                asset_entry(5, "fs-lib-a-0.1.0.crate", 12),
                asset_entry(6, "fs-lib-b-0.1.0.crate", 12)
            ])
        )]),
    );
    fake.asset(SLUG, 6, "fs-lib-b-0.1.0.crate", "crate bytes 2", 12);
    let got = fake.run().expect("run");
    let [release] = got.releases.as_slice() else {
        panic!("{:?}", got.refusals)
    };
    assert_eq!(release.assets.len(), 2);
    assert_eq!(release.attested_at, TIME, "the earliest of the two");
    assert_eq!(release.assets[1].attested_at, TIME + 60);
    assert!(release.assets.iter().all(|a| a.run_uri == RUN));
}

#[test]
fn e4_12_an_unattested_asset_is_refused_and_the_attested_one_stays() {
    let _serial = serial();
    let fake = good("rel-e4-12");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([
                asset_entry(5, "fs-lib-a-0.1.0.crate", 12),
                asset_entry(6, "fs-lib-b-0.1.0.crate", 12)
            ])
        )]),
    );
    fake.put(&format!("repos/{SLUG}/releases/assets/6"), "crate bytes 2");
    let got = fake.run().expect("run");
    assert_eq!(got.releases[0].assets.len(), 1);
    assert!(
        got.refusals.iter().any(|r| r.what.contains("fs-lib-b")),
        "{:?}",
        got.refusals
    );
}

/// A release shaped like `actions/library-release/release.sh` makes it: published as a GitHub pre-release (working versions).
#[test]
fn e4_13_a_github_prerelease_flag_decides_nothing_but_a_semver_prerelease_version_does() {
    let _serial = serial();
    let fake = good("rel-e4-13");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            true,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
        )]),
    );
    let got = fake.run().expect("run");
    assert_eq!(got.releases.len(), 1, "{:?}", got.refusals);
    let fake = good("rel-e4-13b");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0-rc.1",
            false,
            true,
            &json!([asset_entry(5, "fs-lib-a-0.1.0-rc.1.crate", 12)])
        )]),
    );
    refused(&fake, "SemVer pre-release");
}

#[test]
fn e4_14_a_per_crate_tag_is_accepted_for_that_crate_only_and_the_real_tag_name_is_attested() {
    let _serial = serial();
    let tag = "fs-lib-a-v0.1.0";
    let fake = good("rel-e4-14");
    *fake.ref_tag.borrow_mut() = Some(tag.into());
    fake.asset(SLUG, 5, "fs-lib-a-0.1.0.crate", "crate bytes 1", 11);
    fake.releases(
        SLUG,
        &json!([release(
            tag,
            false,
            true,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
        )]),
    );
    fake.tag(SLUG, tag, "tag", "ahead");
    let got = fake.run().expect("run");
    let [rel] = got.releases.as_slice() else {
        panic!("{:?}", got.refusals)
    };
    assert_eq!(rel.tag, tag);
    // another crate in the release of a per-crate tag is refused
    let fake = good("rel-e4-14b");
    *fake.ref_tag.borrow_mut() = Some(tag.into());
    fake.asset(SLUG, 5, "fs-lib-a-0.1.0.crate", "crate bytes 1", 11);
    fake.releases(
        SLUG,
        &json!([release(
            tag,
            false,
            true,
            &json!([
                asset_entry(5, "fs-lib-a-0.1.0.crate", 12),
                asset_entry(6, "fs-lib-b-0.1.0.crate", 12)
            ])
        )]),
    );
    fake.tag(SLUG, tag, "tag", "ahead");
    fake.asset(SLUG, 6, "fs-lib-b-0.1.0.crate", "crate bytes 2", 12);
    let got = fake.run().expect("run");
    assert_eq!(got.releases[0].assets.len(), 1);
    assert!(
        got.refusals.iter().any(|r| r.what.contains("fs-lib-b")),
        "{:?}",
        got.refusals
    );
    // the attestation of a per-crate tag that names `refs/tags/v0.1.0` (a rebuilt ref) is refused
    let fake = good("rel-e4-14c");
    fake.releases(
        SLUG,
        &json!([release(
            tag,
            false,
            true,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
        )]),
    );
    fake.tag(SLUG, tag, "tag", "ahead");
    refused(&fake, "source ref");
}
