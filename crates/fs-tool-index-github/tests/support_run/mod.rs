//! Shared fixtures of the whole-run rows: the data lists of a fake tool checkout, an old index folder with real crate files, and the world.

#![allow(dead_code)] // each test file uses a part

use crate::support_crate::crate_bytes;
use crate::support_origin::*;
use crate::support_releases::*;
use fs_tool_index_generator::sha256_hex;

pub const OLD_COMMIT: &str = "eab685cd24414fc1c390af941019cb4df5279b08";

/// The lists: the fake `gh` signs with `SIGNER_SHA` (tag v0.0.19); `fs-old` 0.3.0 is the one import, with the digest of its crate file.
pub fn lists(import_sha: &str) -> Vec<(&'static str, String)> {
    vec![
        ("accepted-release-workflows.toml", format!("changed_by = \"rows\"\n[[workflow]]\nrepo = \"FreeSynergy-Net/fs-tool-release\"\npath = \".github/workflows/release.yml\"\ntag = \"v0.0.19\"\nsha = \"{SIGNER_SHA}\"\n")),
        ("crate-owners-pinned.toml", "changed_by = \"rows\"\n".into()),
        ("crate-owner-transfers.toml", "changed_by = \"rows\"\n".into()),
        ("crate-skip.toml", "changed_by = \"rows\"\n".into()),
        ("allowed-registries.toml", "changed_by = \"rows\"\n".into()),
        ("security-list.toml", "[[approval.prefix]]\nname = \"fs-signing-\"\nreason = \"signing\"\n".into()),
        ("crate-yanks.toml", format!("# source: fs-crates commit {OLD_COMMIT}\n\n")),
        ("crate-import.toml", format!("# source: fs-crates commit {OLD_COMMIT}\n\n[[import]]\nname = \"fs-old\"\nsha256 = \"{import_sha}\"\nversion = \"0.3.0\"\n")),
        ("registry-address.toml", "changed_by = \"rows\"\n[[registry]]\nurl = \"https://repository.freesynergy.net/crates\"\n[[old-registry]]\nurl = \"https://github.com/FreeSynergy-Net/fs-crates\"\n".into()),
        ("expected-additions.toml", format!("# source: fs-crates commit {OLD_COMMIT}\n# freeze: fs-crates commit {OLD_COMMIT}\n\n")),
    ]
}

pub fn old_index(tag: &str, name: &str, version: &str) -> (std::path::PathBuf, String) {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("run-old-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("crates").join(name)).expect("mkdir");
    let bytes = crate_bytes(name, version);
    std::fs::write(
        dir.join("crates")
            .join(name)
            .join(format!("{name}-{version}.crate")),
        &bytes,
    )
    .expect("crate file");
    (dir, sha256_hex(&bytes))
}

pub fn old_row_file(old: &std::path::Path, cksum: &str) {
    let dir = old.join("fs/-l");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("fs-lib-a"),
        format!("{{\"name\":\"fs-lib-a\",\"vers\":\"0.1.0\",\"deps\":[],\"cksum\":\"{cksum}\",\"features\":{{}},\"yanked\":false}}\n"),
    )
    .expect("old row");
}

pub fn lists_files(import_sha: &str) -> Vec<(&'static str, String)> {
    lists(import_sha)
}

pub fn world(
    name: &str,
    old_cksum: &str,
) -> (
    std::path::PathBuf,
    std::path::PathBuf,
    Fake,
    std::path::PathBuf,
) {
    let (old, import_sha) = old_index(name, "fs-old", "0.3.0");
    old_row_file(&old, old_cksum);
    let files = lists_files(&import_sha);
    let (origin, clone) = origin_and_clone(
        name,
        &files
            .iter()
            .map(|(n, t)| (*n, t.as_str()))
            .collect::<Vec<_>>(),
    );
    let fake = good(&format!("rel-{name}"));
    fake.asset(
        SLUG,
        5,
        "fs-lib-a-0.1.0.crate",
        crate_bytes("fs-lib-a", "0.1.0"),
        11,
    );
    let out = fake.dir.join("out");
    (origin, clone, fake, out)
}
