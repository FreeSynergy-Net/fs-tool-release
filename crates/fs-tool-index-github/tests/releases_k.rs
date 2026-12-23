//! Pattern: Arrange-Act-Assert (head e5, the conditions K1-K3 of Advisor4: a tag is checked before any API path is built, an empty answer is an
//! alarm and never "zero releases", and a missing flag is red and never `false`).

mod support_releases;

use serde_json::json;
use support_releases::*;

#[test]
fn k1_01_a_tag_with_a_path_or_shell_character_is_refused_before_any_api_path() {
    let _serial = serial();
    for (n, tag) in [
        "v0.1.0#x",
        "v0.1.0+b",
        "v0.1.0;ls",
        "v1.2",
        "v0.1.0 ",
        "v0.1.0/../x",
        "main",
        "heads/main",
    ]
    .iter()
    .enumerate()
    {
        let fake = good(&format!("rel-k1-01-{n}"));
        fake.releases(
            SLUG,
            &json!([release(
                tag,
                false,
                false,
                &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
            )]),
        );
        // no fixture of this tag exists: building a path for it would fail the run instead of refusing the release
        refused(&fake, "not v<version>");
    }
}

#[test]
fn k1_02_a_semver_prerelease_tag_still_reaches_its_own_refusal() {
    let _serial = serial();
    let fake = good("rel-k1-02");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.2.0-rc.1",
            false,
            false,
            &json!([asset_entry(5, "fs-lib-a-0.2.0-rc.1.crate", 12)])
        )]),
    );
    refused(&fake, "pre-release");
}

#[test]
fn k2_01_an_empty_org_listing_is_an_error_not_zero_releases() {
    let _serial = serial();
    let fake = Fake::new("rel-k2-01");
    fake.org(&json!([]));
    let err = fake.run().expect_err("an empty org is an alarm");
    assert!(err.contains("no repos"), "{err}");
}

#[test]
fn k2_02_an_org_without_one_release_is_an_error_not_an_empty_index() {
    let _serial = serial();
    let fake = Fake::new("rel-k2-02");
    fake.org(&json!([repo(SLUG, false, false)]));
    fake.releases(SLUG, &json!([]));
    let err = fake.run().expect_err("no release at all is an alarm");
    assert!(err.contains("no releases"), "{err}");
}

#[test]
fn k3_01_a_repo_without_fork_or_archived_is_an_error() {
    let _serial = serial();
    for key in ["fork", "archived"] {
        let fake = good("rel-k3-01");
        let mut r = repo(SLUG, false, false);
        r.as_object_mut().expect("object").remove(key);
        fake.org(&json!([r]));
        let err = fake.run().expect_err("a missing flag is red");
        assert!(err.contains(key), "{key}: {err}");
    }
}

#[test]
fn k3_02_a_release_without_a_draft_flag_is_an_error() {
    let _serial = serial();
    let fake = good("rel-k3-02");
    let mut r = release(
        "v0.1.0",
        false,
        false,
        &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)]),
    );
    r.as_object_mut().expect("object").remove("draft");
    fake.releases(SLUG, &json!([r]));
    let err = fake.run().expect_err("a missing draft flag is red");
    assert!(err.contains("draft"), "{err}");
}
