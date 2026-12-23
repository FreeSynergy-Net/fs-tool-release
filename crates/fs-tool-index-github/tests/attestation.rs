mod support_attestation;

use fs_tool_index_github::check_result;
use serde_json::{json, Value};
use support_attestation::*;

#[test]
fn e3_01_the_good_attestation_gives_the_signed_log_time() {
    assert_eq!(run(&[entry()]).map(|c| c.time), Ok(TIME));
}

#[test]
fn e3_02_each_floor_is_red_on_its_own() {
    let c = ["verificationResult", "signature", "certificate"];
    let with = |k: &str, v: Value| mutate(&[c[0], c[1], c[2], k], v);
    let cases: Vec<(&str, Value)> = vec![
        ("issuer", with("issuer", json!("https://evil.example"))),
        ("signer", with("buildSignerURI", json!("https://github.com/FreeSynergy-Net/fs-tool-release/.github/workflows/_release-finalize.yml@refs/tags/v1"))),
        ("signer commit", with("buildSignerDigest", json!("3333333333333333333333333333333333333333"))),
        ("source ref", with("sourceRepositoryRef", json!("refs/heads/main"))),
        ("wrong tag", with("sourceRepositoryRef", json!("refs/tags/v0.2.0"))),
        ("source commit", with("sourceRepositoryDigest", json!("4444444444444444444444444444444444444444"))),
        ("repo id", with("sourceRepositoryIdentifier", json!("78"))),
        ("repo", with("sourceRepositoryURI", json!("https://github.com/FreeSynergy-Net/other"))),
        ("runner", with("runnerEnvironment", json!("self-hosted"))),
        (
            "run of another repo",
            with(
                "runInvocationURI",
                json!("https://github.com/FreeSynergy-Net/other/actions/runs/9/attempts/1"),
            ),
        ),
        ("predicate", mutate(&["verificationResult", "statement", "predicateType"], json!("https://example/other"))),
        ("subject name", mutate(&["verificationResult", "statement", "subject"], json!([{"name": "x.crate", "digest": {"sha256": DIGEST}}]))),
        ("subject digest", mutate(&["verificationResult", "statement", "subject"], json!([{"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": "dead"}}]))),
        ("two subjects", mutate(&["verificationResult", "statement", "subject"], json!([{"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": DIGEST}}, {"name": "b", "digest": {"sha256": "e"}}]))),
    ];
    for (what, bad) in cases {
        assert!(run(&[bad]).is_err(), "floor `{what}` did not refuse");
    }
}

#[test]
fn e3_03_only_a_tlog_time_counts() {
    let tsa = mutate(
        &["verificationResult", "verifiedTimestamps"],
        json!([{"type": "TimestampAuthority", "timestamp": "2026-12-23T10:11:12Z"}]),
    );
    let err = run(&[tsa]).expect_err("a TSA time is not enough");
    assert!(err.contains("transparency-log"), "{err}");
    let none = mutate(&["verificationResult", "verifiedTimestamps"], json!([]));
    assert!(run(&[none]).is_err());
    let missing = mutate(&["verificationResult", "verifiedTimestamps"], Value::Null);
    assert!(run(&[missing]).is_err());
    let garbage = mutate(
        &["verificationResult", "verifiedTimestamps"],
        json!([{"type": "Tlog", "timestamp": "yesterday"}]),
    );
    assert!(run(&[garbage]).is_err());
}

#[test]
fn e3_04_a_second_valid_attestation_of_an_unlisted_signer_refuses_the_asset() {
    let other = mutate(
        &[
            "verificationResult",
            "signature",
            "certificate",
            "buildSignerDigest",
        ],
        json!("5555555555555555555555555555555555555555"),
    );
    assert_eq!(run(&[entry()]).map(|c| c.time), Ok(TIME));
    assert!(run(&[entry(), other]).is_err());
}

#[test]
fn e3_05_not_json_or_empty_is_red() {
    assert!(check_result("not json", &expect()).is_err());
    assert!(check_result("[]", &expect()).is_err());
    assert!(check_result("{}", &expect()).is_err());
}

// ---- the whole object with a fake gh

#[test]
fn e5_01_a_time_field_with_a_sign_or_a_letter_is_red() {
    for stamp in [
        "+026-12-23T10:11:12Z",
        "2026-+1-23T10:11:12Z",
        "2026-12-+3T10:11:12Z",
        "2026-12-23T+0:11:12Z",
        "2026-12-23T10:-1:12Z",
        "2026-12-23T10:11:+2Z",
        "2026-12-23T10:11:12+0a:00",
    ] {
        let signed = mutate(
            &["verificationResult", "verifiedTimestamps"],
            json!([{"type": "Tlog", "timestamp": stamp}]),
        );
        assert!(run(&[signed]).is_err(), "{stamp} must be red");
    }
}

#[test]
fn e5_02_the_trigger_and_the_build_config_are_pinned() {
    let cert = |key: &str, value: Value| {
        mutate(
            &["verificationResult", "signature", "certificate", key],
            value,
        )
    };
    for (what, bad) in [
        ("a pull request trigger", cert("buildTrigger", json!("pull_request"))),
        ("a schedule trigger", cert("buildTrigger", json!("schedule"))),
        ("no trigger", cert("buildTrigger", Value::Null)),
        ("another repo", cert("buildConfigURI", json!("https://github.com/FreeSynergy-Net/other/.github/workflows/release.yml@refs/tags/v0.1.0"))),
        ("another ref", cert("buildConfigURI", json!("https://github.com/FreeSynergy-Net/fs-lib-a/.github/workflows/release.yml@refs/heads/main"))),
        ("a file outside the workflows folder", cert("buildConfigURI", json!("https://github.com/FreeSynergy-Net/fs-lib-a/evil.yml@refs/tags/v0.1.0"))),
        ("another workflow file of the repo", cert("buildConfigURI", json!("https://github.com/FreeSynergy-Net/fs-lib-a/.github/workflows/other.yml@refs/tags/v0.1.0"))),
        ("no config", cert("buildConfigURI", Value::Null)),
    ] {
        assert!(run(&[bad]).is_err(), "{what} must be red");
    }
    assert!(run(&[cert("buildTrigger", json!("workflow_dispatch"))]).is_ok());
}
