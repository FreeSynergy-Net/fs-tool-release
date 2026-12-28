mod support_attestation;

use fs_tool_index_github::check_result;
use serde_json::{json, Value};
use support_attestation::*;

#[test]
fn e3_01_the_good_attestation_gives_the_signed_log_time() {
    assert_eq!(run(&[entry()]).map(|c| c.time), Ok(TIME));
}

#[test]
fn e3_01b_a_statement_of_five_crates_gives_the_time_for_the_one_asset() {
    let many = mutate(
        &["verificationResult", "statement", "subject"],
        json!([
            {"name": "a-0.1.0.crate", "digest": {"sha256": "a1"}},
            {"name": "b-0.1.0.crate", "digest": {"sha256": "b2"}},
            {"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": DIGEST}},
            {"name": "c-0.1.0.crate", "digest": {"sha256": "c3"}},
            {"name": "d-0.1.0.crate", "digest": {"sha256": "d4"}}
        ]),
    );
    assert_eq!(run(&[many]).map(|c| c.time), Ok(TIME));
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
        ("subject twice", mutate(&["verificationResult", "statement", "subject"], json!([{"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": DIGEST}}, {"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": DIGEST}}]))),
        ("subject twice other digest", mutate(&["verificationResult", "statement", "subject"], json!([{"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": DIGEST}}, {"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": "e"}}]))),
        ("subject missing among many", mutate(&["verificationResult", "statement", "subject"], json!([{"name": "b-0.1.0.crate", "digest": {"sha256": "e"}}, {"name": "c-0.1.0.crate", "digest": {"sha256": DIGEST}}]))),
        ("subject digest among many", mutate(&["verificationResult", "statement", "subject"], json!([{"name": "b-0.1.0.crate", "digest": {"sha256": "e"}}, {"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": "e"}}]))),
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

/// `e6_01`: the signer is ONE listed row (workflow, tag, commit). The commit of a listed pair signing from another file or another repo is red; a second listed
/// signer (the tool split: the release workflow born in another repo) is accepted at its own pair and only there.
#[test]
fn e6_01_the_signer_is_one_listed_workflow_at_one_commit() {
    use fs_tool_index_github::Signer;
    let c = ["verificationResult", "signature", "certificate"];
    let uri = |repo: &str, file: &str| {
        mutate(
            &[c[0], c[1], c[2], "buildSignerURI"],
            json!(format!(
                "https://github.com/{repo}/.github/workflows/{file}@refs/tags/v0.0.19"
            )),
        )
    };
    let run_with = |signers: Vec<Signer>, entry: Value| {
        let mut expect = expect();
        expect.signers = signers;
        check_result(&Value::Array(vec![entry]).to_string(), &expect)
    };
    let tool = || Signer {
        workflow: "FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml".into(),
        tag: "v0.0.19".into(),
        sha: SIGNER_SHA.into(),
    };
    // The listed pair at a tag: accepted.
    assert!(run_with(vec![tool()], entry()).is_ok());
    // The same commit, another file of the same repo: red.
    assert!(run_with(
        vec![tool()],
        uri("FreeSynergy-Net/fs-tool-release", "other.yml")
    )
    .is_err());
    // The same commit and file name in another repo: red.
    assert!(run_with(
        vec![tool()],
        uri("FreeSynergy-Net/fs-tool-ci", "release.yml")
    )
    .is_err());
    // The tool split: a second pair in another repo is accepted at its own URI, and the old pair no longer vouches for it.
    let ci = Signer {
        workflow: "FreeSynergy-Net/fs-tool-ci/.github/workflows/release.yml".into(),
        tag: "v0.0.19".into(),
        sha: SIGNER_SHA.into(),
    };
    assert!(run_with(
        vec![tool(), ci.clone()],
        uri("FreeSynergy-Net/fs-tool-ci", "release.yml")
    )
    .is_ok());
    assert!(
        run_with(vec![ci], entry()).is_err(),
        "the tool's file is not listed any more"
    );
    // No pair listed: nothing is accepted.
    assert!(run_with(vec![], entry()).is_err());
    // The tag is the listed tag, exactly: a later or earlier tag of the same file at the same commit is red.
    let other_tag = mutate(
        &[c[0], c[1], c[2], "buildSignerURI"],
        json!("https://github.com/FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@refs/tags/v0.0.20"),
    );
    assert!(run_with(vec![tool()], other_tag).is_err());
    let longer_tag = mutate(
        &[c[0], c[1], c[2], "buildSignerURI"],
        json!("https://github.com/FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@refs/tags/v0.0.19-evil"),
    );
    assert!(
        run_with(vec![tool()], longer_tag).is_err(),
        "a tag that only starts with the listed one"
    );
    // A listed workflow must be followed by a tag ref: a branch ref is red.
    let branch = mutate(
        &[c[0], c[1], c[2], "buildSignerURI"],
        json!("https://github.com/FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@refs/heads/main"),
    );
    assert!(run_with(vec![tool()], branch).is_err());
}

/// A caller that pins the reusable release workflow by COMMIT gets a certificate whose signer URI ends in `@<sha>`: that is the listed commit
/// itself and is accepted for a row without a tag; a branch ref, another commit and a tag the row does not list are red.
#[test]
fn a_signer_pinned_by_commit_is_accepted_at_exactly_its_listed_commit() {
    use fs_tool_index_github::Signer;
    let c = ["verificationResult", "signature", "certificate"];
    let by_ref = |reference: &str| {
        mutate(
            &[c[0], c[1], c[2], "buildSignerURI"],
            json!(format!(
                "https://github.com/FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@{reference}"
            )),
        )
    };
    let run_with = |entry: Value| {
        let mut expect = expect();
        expect.signers = vec![Signer {
            workflow: "FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml".into(),
            tag: String::new(),
            sha: SIGNER_SHA.into(),
        }];
        check_result(&Value::Array(vec![entry]).to_string(), &expect)
    };
    assert!(run_with(by_ref(SIGNER_SHA)).is_ok());
    assert!(run_with(by_ref("refs/heads/main")).is_err());
    assert!(
        run_with(by_ref("refs/tags/v0.0.19")).is_err(),
        "the row lists no tag"
    );
    assert!(
        run_with(by_ref(&"9".repeat(40))).is_err(),
        "another commit in the ref"
    );
}
