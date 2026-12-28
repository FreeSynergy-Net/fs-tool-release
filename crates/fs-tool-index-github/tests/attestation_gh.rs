//! Pattern: Arrange-Act-Assert (head e3: the floors of the attestation check, one red row per floor, over JSON fixtures; and the whole object with a
//! FAKE `gh` script that prints the fixture). Scratch folders are under cargo's target tmp dir, never `/tmp`.

use fs_tool_index_generator::Attestations;
use fs_tool_index_github::{check_result, GhAttestations};

mod support_attestation;
mod support_gh;
use serde_json::{json, Value};
use support_attestation::*;
use support_gh::*;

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
    assert_eq!(
        attest.verified(&release, &asset),
        Ok(SIGNER_SHA.to_string())
    );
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
        "--limit 100",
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
    assert_eq!(outcome, Ok(SIGNER_SHA.to_string()));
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
        Ok(SIGNER_SHA.to_string()),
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
    // the tag name sits in the source ref and in the build config
    let ok: Value = serde_json::from_str(
        &entry()
            .to_string()
            .replace("refs/tags/v0.1.0", "refs/tags/fs-lib-a-v0.1.0"),
    )
    .expect("json");
    let json = Value::Array(vec![ok]).to_string();
    assert_eq!(check_result(&json, &per_crate).map(|c| c.time), Ok(TIME));
    // a ref REBUILT from the version (`v0.1.0`) is not the real tag `fs-lib-a-v0.1.0`
    assert!(run(&[entry()]).is_ok());
    let rebuilt = Value::Array(vec![entry()]).to_string();
    assert!(check_result(&rebuilt, &per_crate).is_err());
}
