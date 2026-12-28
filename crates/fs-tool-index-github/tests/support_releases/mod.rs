//! Pattern: Arrange-Act-Assert (head e4: the release objects over a FAKE `gh` that answers every `gh api <path>` from a fixture file named by the
//! path, and `gh attestation verify <file>` from `verify_<file name>.json`; scratch folders are under cargo's target tmp dir, never `/tmp`).
#![allow(dead_code)] // each test file uses a part

use std::path::PathBuf;

use fs_tool_index_generator::{sha256_hex, AcceptedWorkflow};
use fs_tool_index_github::{Gh, GhDownloader, GhReleases};
use serde_json::{json, Value};

pub const SIGNER_SHA: &str = "1111111111111111111111111111111111111111";
pub const COMMIT: &str = "2222222222222222222222222222222222222222";
pub const TAG_OBJECT: &str = "3333333333333333333333333333333333333333";
pub const RUN: &str = "https://github.com/FreeSynergy-Net/fs-lib-a/actions/runs/9/attempts/1";
pub const SLUG: &str = "FreeSynergy-Net/fs-lib-a";
pub const TIME: u64 = 1_798_020_672;

pub fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The file name of an api path: every character that is not a letter or digit becomes `_` (the fake `gh` does the same with `tr`).
pub fn key(path: &str) -> String {
    path.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

pub struct Fake {
    pub dir: PathBuf,
    /// The tag name the fixtures attest (default `v<version>` of the asset).
    pub ref_tag: std::cell::RefCell<Option<String>>,
}

impl Fake {
    pub fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("api")).expect("mkdir");
        std::fs::create_dir_all(dir.join("scratch")).expect("mkdir");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("scratch"), std::fs::Permissions::from_mode(0o700))
                .expect("chmod");
        }
        let script = "#!/bin/sh\nD=\"$(dirname \"$0\")\"\nif [ \"$1\" = attestation ]; then f=\"$D/verify_$(basename \"$3\").json\"; [ -f \"$f\" ] && cat \"$f\" && exit 0; echo 'no attestation' >&2; exit 1; fi\nfor a; do p=\"$a\"; done\nf=\"$D/api/$(printf %s \"$p\" | tr -c 'A-Za-z0-9' '_')\"\nif [ -f \"$f.404\" ]; then echo 'gh: Not Found (HTTP 404)' >&2; exit 1; fi\nif [ -f \"$f\" ]; then cat \"$f\"; else echo \"no fixture $p\" >&2; exit 1; fi\n";
        let gh = dir.join("gh");
        std::fs::write(&gh, script).expect("script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        }
        Self {
            dir,
            ref_tag: std::cell::RefCell::new(None),
        }
    }

    pub fn put(&self, path: &str, content: &str) {
        std::fs::write(self.dir.join("api").join(key(path)), content).expect("fixture");
    }

    /// The path answers HTTP 404 (the fake `gh` exits 1 with `HTTP 404` on stderr).
    pub fn put_404(&self, path: &str) {
        std::fs::write(self.dir.join("api").join(format!("{}.404", key(path))), "")
            .expect("fixture");
    }

    pub fn put_json(&self, path: &str, value: &Value) {
        self.put(path, &value.to_string());
    }

    pub fn gh(&self) -> Gh {
        Gh::at(&self.dir.join("gh"))
    }

    pub fn run(&self) -> Result<fs_tool_index_github::Collected, String> {
        let accepted = vec![AcceptedWorkflow {
            repo: "FreeSynergy-Net/fs-tool-release".into(),
            path: ".github/workflows/release.yml".into(),
            tag: "v0.0.19".into(),
            sha: SIGNER_SHA.into(),
        }];
        let downloader = GhDownloader::new(self.gh(), &self.dir.join("scratch"));
        GhReleases::new(self.gh(), accepted)
            .collect(&downloader)
            .map_err(|e| e.to_string())
    }

    /// One org with the given repos (a slurped list: one page).
    pub fn org(&self, repos: &Value) {
        self.put_json(
            "orgs/FreeSynergy-Net/repos?per_page=100&type=all",
            &json!([repos]),
        );
    }

    pub fn releases(&self, slug: &str, releases: &Value) {
        self.put_json(
            &format!("repos/{slug}/releases?per_page=100"),
            &json!([releases]),
        );
    }

    /// The tag of `tag` is annotated (`kind` = "tag") or lightweight (`kind` = "commit"), points to COMMIT, and main is `status` from it.
    pub fn tag(&self, slug: &str, tag: &str, kind: &str, status: &str) {
        self.put_json(
            &format!("repos/{slug}/git/ref/tags/{tag}"),
            &json!({"object": {"type": kind, "sha": TAG_OBJECT}}),
        );
        self.put_json(
            &format!("repos/{slug}/git/tags/{TAG_OBJECT}"),
            &json!({"object": {"type": "commit", "sha": COMMIT}}),
        );
        self.put_json(
            &format!("repos/{slug}/compare/{COMMIT}...heads/main"),
            &json!({"status": status}),
        );
    }

    /// An asset: its bytes behind the download path, the attestation fixture for its file, the list of attestations of its digest.
    pub fn asset(&self, slug: &str, id: u64, file: &str, bytes: impl AsRef<[u8]>, minute: u8) {
        let bytes = bytes.as_ref();
        std::fs::write(
            self.dir
                .join("api")
                .join(key(&format!("repos/{slug}/releases/assets/{id}"))),
            bytes,
        )
        .expect("asset bytes");
        let digest = sha256_hex(bytes);
        let crate_name = file.trim_end_matches(".crate");
        let entry = json!([{"verificationResult": {
            "statement": {"predicateType": "https://slsa.dev/provenance/v1",
                "subject": [{"name": file, "digest": {"sha256": digest}}]},
            "signature": {"certificate": {
                "issuer": "https://token.actions.githubusercontent.com",
                "buildSignerURI": "https://github.com/FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@refs/tags/v0.0.19",
                "buildSignerDigest": SIGNER_SHA,
                "sourceRepositoryRef": format!("refs/tags/{}", self.ref_tag.borrow().clone().unwrap_or_else(|| format!("v{}", crate_name.rsplit('-').next().unwrap_or("")))),
                "sourceRepositoryDigest": COMMIT,
                "sourceRepositoryIdentifier": "77",
                "sourceRepositoryURI": format!("https://github.com/{slug}"),
                "runnerEnvironment": "github-hosted",
                "buildTrigger": "push",
                "buildConfigURI": format!("https://github.com/{slug}/.github/workflows/release.yml@refs/tags/{}", self.ref_tag.borrow().clone().unwrap_or_else(|| format!("v{}", crate_name.rsplit('-').next().unwrap_or("")))),
                "runInvocationURI": format!("https://github.com/{slug}/actions/runs/9/attempts/1")}},
            "verifiedTimestamps": [{"type": "Tlog", "timestamp": format!("2026-12-23T10:{minute:02}:12Z")}]}}]);
        std::fs::write(
            self.dir.join(format!("verify_{file}.json")),
            entry.to_string(),
        )
        .expect("verify");
        self.put_json(
            &format!("repos/{slug}/attestations/sha256:{digest}?per_page=100"),
            &json!({"attestations": [{}]}),
        );
    }
}

pub fn repo(slug: &str, fork: bool, archived: bool) -> Value {
    json!({"full_name": slug, "id": 77, "fork": fork, "archived": archived})
}

pub fn release(tag: &str, draft: bool, prerelease: bool, assets: &Value) -> Value {
    json!({"tag_name": tag, "draft": draft, "prerelease": prerelease, "assets": assets})
}

pub fn asset_entry(id: u64, name: &str, size: u64) -> Value {
    json!({"id": id, "name": name, "size": size})
}

/// The fake with one good repo and one good release `v0.1.0` of `fs-lib-a`.
pub fn good(name: &str) -> Fake {
    let fake = Fake::new(name);
    fake.org(&json!([repo(SLUG, false, false)]));
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
        )]),
    );
    fake.tag(SLUG, "v0.1.0", "tag", "ahead");
    fake.asset(SLUG, 5, "fs-lib-a-0.1.0.crate", "crate bytes 1", 11);
    fake
}

pub fn refused(fake: &Fake, needle: &str) {
    let got = fake.run().expect("a refusal is not an error");
    assert!(got.releases.is_empty(), "{:?}", got.releases);
    assert!(
        got.refusals.iter().any(|r| r.what.contains(needle)),
        "{needle}: {:?}",
        got.refusals
    );
}
