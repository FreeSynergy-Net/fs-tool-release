//! Shared fixtures of the tests with a FAKE `gh` script: a scratch folder, the world of one downloaded asset, the accepted rows and a script body that prints a JSON.
//! Scratch folders are under cargo's target tmp dir, never `/tmp`.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use fs_tool_index_generator::{AcceptedWorkflow, Asset, Release, RepoFacts};
use fs_tool_index_github::{Downloaded, Downloads, Gh};
use serde_json::Value;

use crate::support_attestation::{DIGEST, RUN, SIGNER_SHA, TAG_COMMIT, TIME};

pub fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

pub fn world(dir: &std::path::Path, gh_body: &str) -> (Gh, Downloads, Release, Asset) {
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

pub fn accepted() -> Vec<AcceptedWorkflow> {
    vec![AcceptedWorkflow {
        repo: "FreeSynergy-Net/fs-tool-release".into(),
        path: ".github/workflows/release.yml".into(),
        tag: "v0.0.19".into(),
        sha: SIGNER_SHA.into(),
    }]
}

pub fn printing(json: &Value) -> String {
    format!("cat <<'EOF'\n{json}\nEOF")
}
