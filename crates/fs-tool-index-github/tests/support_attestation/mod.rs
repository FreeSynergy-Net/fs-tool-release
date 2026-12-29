//! Shared fixtures of the attestation tests: one good attestation entry, the expectations, and a way to mutate one value.

use fs_tool_index_github::{check_result, Expect, Signer};
use serde_json::{json, Value};

pub const SIGNER_SHA: &str = "1111111111111111111111111111111111111111";
pub const RUN: &str = "https://github.com/FreeSynergy-Net/fs-lib-a/actions/runs/9/attempts/1";
pub const TAG_COMMIT: &str = "2222222222222222222222222222222222222222";
pub const DIGEST: &str = "abc123";

pub fn expect() -> Expect {
    Expect {
        repo_slug: "FreeSynergy-Net/fs-lib-a".into(),
        repo_id: 77,
        version: "0.1.0".into(),
        tag: "v0.1.0".into(),
        tag_commit: TAG_COMMIT.into(),
        subject_name: "fs-lib-a-0.1.0.crate".into(),
        sha256: DIGEST.into(),
        former_slugs: Vec::new(),
        org_id: 0,
        signers: vec![Signer {
            workflow: "FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml".into(),
            tag: "v0.0.19".into(),
            sha: SIGNER_SHA.into(),
        }],
    }
}

pub fn entry() -> Value {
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
            "runnerEnvironment": "github-hosted", "runInvocationURI": RUN,
            "buildTrigger": "push",
            "buildConfigURI": "https://github.com/FreeSynergy-Net/fs-lib-a/.github/workflows/release.yml@refs/tags/v0.1.0"}},
        "verifiedTimestamps": [{"type": "Tlog", "uri": "https://rekor", "timestamp": "2026-12-23T10:11:12Z"}]}})
}

/// 2026-12-23T10:11:12Z in seconds.
pub const TIME: u64 = 1_798_020_672;

pub fn run(entries: &[Value]) -> Result<fs_tool_index_github::Checked, String> {
    check_result(&Value::Array(entries.to_vec()).to_string(), &expect())
}

pub fn mutate(path: &[&str], value: Value) -> Value {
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
