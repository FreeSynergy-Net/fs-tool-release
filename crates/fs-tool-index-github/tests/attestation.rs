//! Pattern: Arrange-Act-Assert (head e3: the floors of the attestation check, one red row per floor, over JSON fixtures; and the whole object with a
//! FAKE `gh` script that prints the fixture). Scratch folders are under cargo's target tmp dir, never `/tmp`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use fs_tool_index_generator::{AcceptedWorkflow, Asset, Attestations, Release, RepoFacts};
use fs_tool_index_github::{check_result, Downloaded, Downloads, Expect, Gh, GhAttestations};
use serde_json::{json, Value};

const SIGNER_SHA: &str = "1111111111111111111111111111111111111111";
const RUN: &str = "https://github.com/FreeSynergy-Net/fs-lib-a/actions/runs/9/attempts/1";
const TAG_COMMIT: &str = "2222222222222222222222222222222222222222";
const DIGEST: &str = "abc123";

fn expect() -> Expect {
    Expect {
        repo_slug: "FreeSynergy-Net/fs-lib-a".into(),
        repo_id: 77,
        version: "0.1.0".into(),
        tag: "v0.1.0".into(),
        tag_commit: TAG_COMMIT.into(),
        subject_name: "fs-lib-a-0.1.0.crate".into(),
        sha256: DIGEST.into(),
        signer_shas: vec![SIGNER_SHA.into()],
    }
}

fn entry() -> Value {
    json!({"attestation": {}, "verificationResult": {
        "statement": {"predicateType": "https://slsa.dev/provenance/v1",
            "subject": [{"name": "fs-lib-a-0.1.0.crate", "digest": {"sha256": DIGEST}}]},
        "signature": {"certificate": {
            "issuer": "https://token.actions.githubusercontent.com",
            "buildSignerURI": "https://github.com/FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@refs/tags/v0.0.19",
            "buildSignerDigest": SIGNER_SHA,
            "sourceRepositoryRef": "refs/tags/v0.1.0",
            "sourceRepositoryDigest": TAG_COMMIT,
            "sourceRepositoryIdentifier": "77",
            "sourceRepositoryURI": "https://github.com/FreeSynergy-Net/fs-lib-a",
            "runnerEnvironment": "github-hosted", "runInvocationURI": RUN}},
        "verifiedTimestamps": [{"type": "Tlog", "uri": "https://rekor", "timestamp": "2026-12-23T10:11:12Z"}]}})
}

/// 2026-12-23T10:11:12Z in seconds.
const TIME: u64 = 1_798_020_672;

fn run(entries: &[Value]) -> Result<fs_tool_index_github::Checked, String> {
    check_result(&Value::Array(entries.to_vec()).to_string(), &expect())
}

fn mutate(path: &[&str], value: Value) -> Value {
    let mut v = entry();
    let mut at = &mut v;
    for (i, key) in path.iter().enumerate() {
        if i + 1 == path.len() {
            at[*key] = value;
            break;
        }
        at = &mut at[*key];
    }
    v
}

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

fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn world(dir: &std::path::Path, gh_body: &str) -> (Gh, Downloads, Release, Asset) {
    let path = dir.join("gh");
    // `gh api ...` answers the list of attestations of the digest (as many as the file `listed` says, default 1); anything else runs `gh_body`
    let listed = std::fs::read_to_string(dir.join("listed")).unwrap_or_else(|_| "1".into());
    let list = format!(
        "{{\"attestations\":[{}]}}",
        vec!["{}"; listed.trim().parse().unwrap_or(1)].join(",")
    );
    let script =
        format!("#!/bin/sh\nif [ \"$1\" = api ]; then echo '{list}'; exit 0; fi\n{gh_body}\n");
    std::fs::write(&path, script).expect("script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let file = dir.join("fs-lib-a-0.1.0.crate");
    std::fs::write(&file, b"x").expect("file");
    let asset = Asset {
        name: "fs-lib-a".into(),
        version: "0.1.0".into(),
        sha256: DIGEST.into(),
        attested_at: TIME,
        run_uri: RUN.into(),
    };
    let downloads = Downloads(BTreeMap::from([(
        ("fs-lib-a".to_string(), "0.1.0".to_string()),
        Downloaded {
            path: file,
            sha256: DIGEST.into(),
            size: 1,
        },
    )]));
    let release = Release {
        repo: RepoFacts {
            slug: "FreeSynergy-Net/fs-lib-a".into(),
            id: 77,
            fork: false,
            archived: false,
        },
        tag: "v0.1.0".into(),
        tag_commit: TAG_COMMIT.into(),
        attested_at: TIME,
        assets: vec![asset.clone()],
    };
    (Gh::at(&path), downloads, release, asset)
}

fn accepted() -> Vec<AcceptedWorkflow> {
    vec![AcceptedWorkflow {
        tag: "v0.0.19".into(),
        sha: SIGNER_SHA.into(),
    }]
}

fn printing(json: &Value) -> String {
    format!("cat <<'EOF'\n{json}\nEOF")
}

#[test]
fn e3_06_the_object_accepts_a_good_run_and_passes_every_pinned_flag() {
    let _serial = serial();
    let dir = scratch("attest-e3-06");
    let record = dir.join("args");
    let body = format!(
        "echo \"$@\" > {}\n{}",
        record.display(),
        printing(&json!([entry()]))
    );
    let (gh, downloads, release, asset) = world(&dir, &body);
    let attest = GhAttestations::new(gh, &downloads, accepted());
    assert_eq!(attest.verified(&release, &asset), Ok(()));
    let args = std::fs::read_to_string(record).expect("args");
    for flag in [
        "--deny-self-hosted-runners",
        "--predicate-type https://slsa.dev/provenance/v1",
        "--cert-oidc-issuer https://token.actions.githubusercontent.com",
        "--hostname github.com",
        "--source-ref refs/tags/v0.1.0",
        &format!("--source-digest {TAG_COMMIT}"),
        &format!("--signer-digest {SIGNER_SHA}"),
        "--signer-workflow FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml",
        "--repo FreeSynergy-Net/fs-lib-a",
    ] {
        assert!(args.contains(flag), "missing `{flag}` in {args}");
    }
}

#[test]
fn e3_07_an_empty_list_a_failing_gh_or_another_time_is_red() {
    let _serial = serial();
    let dir = scratch("attest-e3-07");
    let (gh, downloads, release, asset) = world(&dir, &printing(&json!([entry()])));
    assert!(
        GhAttestations::new(gh.clone(), &downloads, vec![])
            .verified(&release, &asset)
            .is_err(),
        "empty list"
    );
    let mut later = asset.clone();
    later.attested_at = TIME + 1;
    assert!(
        GhAttestations::new(gh.clone(), &downloads, accepted())
            .verified(&release, &later)
            .is_err(),
        "time differs"
    );
    let mut other_run = asset.clone();
    other_run.run_uri = "other".into();
    assert!(
        GhAttestations::new(gh, &downloads, accepted())
            .verified(&release, &other_run)
            .is_err(),
        "run differs"
    );
    let dir2 = scratch("attest-e3-07b");
    let (gh, downloads, release, asset) = world(&dir2, "exit 1");
    assert!(
        GhAttestations::new(gh, &downloads, accepted())
            .verified(&release, &asset)
            .is_err(),
        "gh fails"
    );
}

#[test]
fn e3_08_a_digest_that_differs_from_the_download_is_red() {
    let _serial = serial();
    let dir = scratch("attest-e3-08");
    let (gh, downloads, release, mut asset) = world(&dir, &printing(&json!([entry()])));
    asset.sha256 = "other".into();
    assert!(GhAttestations::new(gh, &downloads, accepted())
        .verified(&release, &asset)
        .is_err());
}

#[test]
fn e3_09_the_gh_version_line_is_reported() {
    let _serial = serial();
    let dir = scratch("attest-e3-09");
    let (gh, downloads, _, _) = world(&dir, "echo 'gh version 2.99.0 (2026-12-01)'");
    assert_eq!(
        GhAttestations::new(gh, &downloads, accepted())
            .gh_version()
            .expect("version"),
        "gh version 2.99.0 (2026-12-01)"
    );
}

#[test]
fn e3_10_any_rfc3339_offset_gives_the_same_epoch_as_z() {
    for stamp in [
        "2026-12-23T11:11:12+01:00",
        "2026-12-23T10:11:12+00:00",
        "2026-12-23T05:41:12-04:30",
        "2026-12-23T10:11:12.987Z",
        "2026-12-23T11:11:12.5+01:00",
    ] {
        let bad = mutate(
            &["verificationResult", "verifiedTimestamps"],
            json!([{"type": "Tlog", "timestamp": stamp}]),
        );
        assert_eq!(run(&[bad]).map(|c| c.time), Ok(TIME), "{stamp}");
    }
    for stamp in [
        "2026-12-23T10:11:12",
        "2026-12-23T10:11:12+0100",
        "2026-12-23T10:11:12+25:00",
        "2026-12-23T10:11:12.Z",
        "2026-12-23 10:11:12Z",
    ] {
        let bad = mutate(
            &["verificationResult", "verifiedTimestamps"],
            json!([{"type": "Tlog", "timestamp": stamp}]),
        );
        assert!(run(&[bad]).is_err(), "{stamp}");
    }
}

#[test]
fn e3_11_the_child_runs_in_utc_with_only_the_token_and_no_host_variables() {
    let _serial = serial();
    let dir = scratch("attest-e3-11");
    let record = dir.join("env");
    let body = format!(
        "env > {}\n{}",
        record.display(),
        printing(&json!([entry()]))
    );
    let (gh, downloads, release, asset) = world(&dir, &body);
    std::env::set_var("GH_HOST", "evil.example");
    let outcome = GhAttestations::new(gh, &downloads, accepted()).verified(&release, &asset);
    std::env::remove_var("GH_HOST");
    assert_eq!(outcome, Ok(()));
    let env = std::fs::read_to_string(record).expect("env");
    assert!(env.lines().any(|l| l == "TZ=UTC"), "{env}");
    assert!(
        !env.contains("GH_HOST") && !env.contains("GH_REPO"),
        "{env}"
    );
}

#[test]
fn e3_12_a_second_attestation_that_gh_dropped_is_found_by_the_api_list() {
    let _serial = serial();
    let dir = scratch("attest-e3-12");
    std::fs::write(dir.join("listed"), "2").expect("listed");
    let (gh, downloads, release, asset) = world(&dir, &printing(&json!([entry()])));
    let err = GhAttestations::new(gh, &downloads, accepted())
        .verified(&release, &asset)
        .expect_err("two listed, one verified");
    assert!(err.contains("another signer"), "{err}");
    let dir = scratch("attest-e3-12b");
    let (gh, downloads, release, asset) = world(&dir, &printing(&json!([entry()])));
    assert_eq!(
        GhAttestations::new(gh, &downloads, accepted()).verified(&release, &asset),
        Ok(()),
        "one listed, one verified"
    );
}

#[test]
fn e3_13_a_failure_carries_a_bounded_tail_of_stderr() {
    let _serial = serial();
    let dir = scratch("attest-e3-13");
    let (gh, downloads, release, asset) = world(&dir, "i=0; while [ $i -lt 400 ]; do echo 'noise noise noise noise' >&2; i=$((i+1)); done; echo 'the real reason' >&2; exit 1");
    let err = GhAttestations::new(gh, &downloads, accepted())
        .verified(&release, &asset)
        .expect_err("fails");
    assert!(err.contains("the real reason"), "{err}");
    assert!(err.len() < 1500, "{}", err.len());
}

#[test]
fn e3_14_the_source_ref_is_the_real_tag_name_for_both_tag_forms() {
    let mut per_crate = expect();
    per_crate.tag = "fs-lib-a-v0.1.0".into();
    let ok = mutate(
        &[
            "verificationResult",
            "signature",
            "certificate",
            "sourceRepositoryRef",
        ],
        json!("refs/tags/fs-lib-a-v0.1.0"),
    );
    let json = Value::Array(vec![ok]).to_string();
    assert_eq!(check_result(&json, &per_crate).map(|c| c.time), Ok(TIME));
    // a ref REBUILT from the version (`v0.1.0`) is not the real tag `fs-lib-a-v0.1.0`
    assert!(run(&[entry()]).is_ok());
    let rebuilt = Value::Array(vec![entry()]).to_string();
    assert!(check_result(&rebuilt, &per_crate).is_err());
}
