//! `e6_02`: with several listed rows, each `gh attestation verify` ask is judged against its own row only.
//!
//! Pattern: Arrange-Act-Assert (a FAKE `gh` script that prints the fixture and records its arguments).

#[allow(dead_code)]
mod support_attestation;
mod support_gh;

use fs_tool_index_generator::{AcceptedWorkflow, Attestations};
use fs_tool_index_github::GhAttestations;
use serde_json::json;
use support_attestation::*;
use support_gh::*;

/// `e6_02`: each ask judges the certificate against the pair it asked about only. With two listed rows, a certificate of
/// the SECOND row is red at the ask of the first and accepted at the ask of the second: two `gh attestation verify` calls, in the order of
/// the list, each with its own `--signer-workflow`.
#[test]
fn e6_02_each_ask_is_judged_against_its_own_pair() {
    let _serial = serial();
    let dir = scratch("attest-e6-02");
    let record = dir.join("args");
    let body = format!(
        "echo \"$@\" >> {}\n{}",
        record.display(),
        printing(&json!([entry()]))
    );
    let (gh, downloads, release, asset) = world(&dir, &body);
    let other = AcceptedWorkflow {
        repo: "FreeSynergy-Net/fs-tool-ci".into(),
        path: ".github/workflows/release.yml".into(),
        tag: "v0.0.19".into(),
        sha: SIGNER_SHA.into(),
    };
    let mut both = vec![other];
    both.extend(accepted());
    let attest = GhAttestations::new(gh, &downloads, both);
    assert_eq!(
        attest.verified(&release, &asset),
        Ok(SIGNER_SHA.to_string())
    );
    let args = std::fs::read_to_string(record).expect("args");
    let asks: Vec<&str> = args
        .lines()
        .filter(|line| line.contains("attestation verify"))
        .collect();
    assert_eq!(asks.len(), 2, "{args}");
    assert!(asks[0]
        .contains("--signer-workflow FreeSynergy-Net/fs-tool-ci/.github/workflows/release.yml"));
    assert!(asks[1].contains(
        "--signer-workflow FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml"
    ));
}
