//! Pattern: Arrange-Act-Assert (head e4: the release objects over a FAKE `gh` that answers every `gh api <path>` from a fixture file named by the
//! path, and `gh attestation verify <file>` from `verify_<file name>.json`; scratch folders are under cargo's target tmp dir, never `/tmp`).

use std::path::PathBuf;

use fs_tool_index_generator::{sha256_hex, AcceptedWorkflow};
use fs_tool_index_github::{Gh, GhDownloader, GhReleases};
use serde_json::{json, Value};

const SIGNER_SHA: &str = "1111111111111111111111111111111111111111";
const COMMIT: &str = "2222222222222222222222222222222222222222";
const TAG_OBJECT: &str = "3333333333333333333333333333333333333333";
const RUN: &str = "https://github.com/FreeSynergy-Net/fs-lib-a/actions/runs/9/attempts/1";
const SLUG: &str = "FreeSynergy-Net/fs-lib-a";
const TIME: u64 = 1_798_020_672;

fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The file name of an api path: every character that is not a letter or digit becomes `_` (the fake `gh` does the same with `tr`).
fn key(path: &str) -> String {
    path.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

struct Fake {
    dir: PathBuf,
    /// The tag name the fixtures attest (default `v<version>` of the asset).
    ref_tag: std::cell::RefCell<Option<String>>,
}

impl Fake {
    fn new(name: &str) -> Self {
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
        let script = "#!/bin/sh\nD=\"$(dirname \"$0\")\"\nif [ \"$1\" = attestation ]; then f=\"$D/verify_$(basename \"$3\").json\"; [ -f \"$f\" ] && cat \"$f\" && exit 0; echo 'no attestation' >&2; exit 1; fi\nfor a; do p=\"$a\"; done\nf=\"$D/api/$(printf %s \"$p\" | tr -c 'A-Za-z0-9' '_')\"\nif [ -f \"$f\" ]; then cat \"$f\"; else echo \"no fixture $p\" >&2; exit 1; fi\n";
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

    fn put(&self, path: &str, content: &str) {
        std::fs::write(self.dir.join("api").join(key(path)), content).expect("fixture");
    }

    fn put_json(&self, path: &str, value: &Value) {
        self.put(path, &value.to_string());
    }

    fn gh(&self) -> Gh {
        Gh::at(&self.dir.join("gh"))
    }

    fn run(&self) -> Result<fs_tool_index_github::Collected, String> {
        let accepted = vec![AcceptedWorkflow {
            tag: "v0.0.19".into(),
            sha: SIGNER_SHA.into(),
        }];
        let downloader = GhDownloader::new(self.gh(), &self.dir.join("scratch"));
        GhReleases::new(self.gh(), accepted).collect(&downloader)
    }

    /// One org with the given repos (a slurped list: one page).
    fn org(&self, repos: &Value) {
        self.put_json(
            "orgs/FreeSynergy-Net/repos?per_page=100&type=all",
            &json!([repos]),
        );
    }

    fn releases(&self, slug: &str, releases: &Value) {
        self.put_json(
            &format!("repos/{slug}/releases?per_page=100"),
            &json!([releases]),
        );
    }

    /// The tag of `tag` is annotated (`kind` = "tag") or lightweight (`kind` = "commit"), points to COMMIT, and main is `status` from it.
    fn tag(&self, slug: &str, tag: &str, kind: &str, status: &str) {
        self.put_json(
            &format!("repos/{slug}/git/ref/tags/{tag}"),
            &json!({"object": {"type": kind, "sha": TAG_OBJECT}}),
        );
        self.put_json(
            &format!("repos/{slug}/git/tags/{TAG_OBJECT}"),
            &json!({"object": {"type": "commit", "sha": COMMIT}}),
        );
        self.put_json(
            &format!("repos/{slug}/compare/{COMMIT}...main"),
            &json!({"status": status}),
        );
    }

    /// An asset: its bytes behind the download path, the attestation fixture for its file, the list of attestations of its digest.
    fn asset(&self, slug: &str, id: u64, file: &str, bytes: &str, minute: u8) {
        self.put(&format!("repos/{slug}/releases/assets/{id}"), bytes);
        let digest = sha256_hex(bytes.as_bytes());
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
                "runInvocationURI": RUN}},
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

fn repo(slug: &str, fork: bool, archived: bool) -> Value {
    json!({"full_name": slug, "id": 77, "fork": fork, "archived": archived})
}

fn release(tag: &str, draft: bool, prerelease: bool, assets: &Value) -> Value {
    json!({"tag_name": tag, "draft": draft, "prerelease": prerelease, "assets": assets})
}

fn asset_entry(id: u64, name: &str, size: u64) -> Value {
    json!({"id": id, "name": name, "size": size})
}

/// The fake with one good repo and one good release `v0.1.0` of `fs-lib-a`.
fn good(name: &str) -> Fake {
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

fn refused(fake: &Fake, needle: &str) {
    let got = fake.run().expect("a refusal is not an error");
    assert!(got.releases.is_empty(), "{:?}", got.releases);
    assert!(
        got.refusals.iter().any(|r| r.what.contains(needle)),
        "{needle}: {:?}",
        got.refusals
    );
}

#[test]
fn e4_01_a_good_release_comes_with_commit_time_run_and_bytes() {
    let _serial = serial();
    let got = good("rel-e4-01").run().expect("run");
    assert!(got.refusals.is_empty(), "{:?}", got.refusals);
    let [release] = got.releases.as_slice() else {
        panic!("{:?}", got.releases)
    };
    assert_eq!(
        (release.tag.as_str(), release.tag_commit.as_str()),
        ("v0.1.0", COMMIT)
    );
    assert_eq!(release.repo.id, 77);
    assert_eq!(release.attested_at, TIME);
    assert_eq!(release.assets[0].attested_at, TIME);
    let asset = &release.assets[0];
    assert_eq!(
        (
            asset.name.as_str(),
            asset.version.as_str(),
            asset.run_uri.as_str()
        ),
        ("fs-lib-a", "0.1.0", RUN)
    );
    assert_eq!(asset.sha256, sha256_hex(b"crate bytes 1"));
    assert!(got
        .downloads
        .0
        .contains_key(&("fs-lib-a".to_string(), "0.1.0".to_string())));
}

#[test]
fn e4_02_forks_and_archived_repos_get_nothing() {
    let _serial = serial();
    let fake = Fake::new("rel-e4-02");
    fake.org(&json!([
        repo("FreeSynergy-Net/f", true, false),
        repo("FreeSynergy-Net/a", false, true)
    ]));
    let got = fake.run().expect("run");
    assert_eq!(got.releases.len(), 0);
    assert_eq!(got.refusals.len(), 2, "{:?}", got.refusals);
}

#[test]
fn e4_03_a_draft_and_a_tag_of_no_known_form_are_refused() {
    let _serial = serial();
    for (tag, draft, pre, needle) in [
        ("v0.1.0", true, false, "draft"),
        ("0.1.0", false, false, "not v<version>"),
    ] {
        let fake = good("rel-e4-03");
        fake.releases(
            SLUG,
            &json!([release(
                tag,
                draft,
                pre,
                &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
            )]),
        );
        refused(&fake, needle);
    }
}

#[test]
fn e4_04_a_lightweight_tag_is_refused() {
    let _serial = serial();
    let fake = good("rel-e4-04");
    fake.tag(SLUG, "v0.1.0", "commit", "ahead");
    refused(&fake, "not annotated");
}

#[test]
fn e4_05_only_ahead_or_identical_means_the_commit_is_on_main() {
    let _serial = serial();
    for (status, ok) in [
        ("ahead", true),
        ("identical", true),
        ("behind", false),
        ("diverged", false),
    ] {
        let fake = good("rel-e4-05");
        fake.tag(SLUG, "v0.1.0", "tag", status);
        let got = fake.run().expect("run");
        assert_eq!(
            got.releases.len(),
            usize::from(ok),
            "{status}: {:?}",
            got.refusals
        );
        if !ok {
            assert!(
                got.refusals.iter().any(|r| r.what.contains("not on main")),
                "{status}"
            );
        }
    }
}

#[test]
fn e4_06_an_asset_that_is_not_crate_dash_tag_version_is_refused() {
    let _serial = serial();
    for file in ["fs-lib-a-0.2.0.crate", "fs lib-0.1.0.crate", "-0.1.0.crate"] {
        let fake = good("rel-e4-06");
        fake.releases(
            SLUG,
            &json!([release(
                "v0.1.0",
                false,
                false,
                &json!([asset_entry(5, file, 12)])
            )]),
        );
        refused(&fake, "not <crate>-0.1.0.crate");
    }
}

#[test]
fn e4_07_an_oversize_asset_and_an_asset_without_size_are_refused_before_a_download() {
    let _serial = serial();
    let fake = good("rel-e4-07");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 11 * 1024 * 1024)])
        )]),
    );
    refused(&fake, "over the cap");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([{"id": 5, "name": "fs-lib-a-0.1.0.crate"}])
        )]),
    );
    refused(&fake, "over the cap");
}

#[test]
fn e4_08_a_release_without_crate_assets_is_ignored_quietly() {
    let _serial = serial();
    let fake = good("rel-e4-08");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([asset_entry(9, "tool-linux.tar.gz", 5)])
        )]),
    );
    let got = fake.run().expect("run");
    assert!(
        got.releases.is_empty() && got.refusals.is_empty(),
        "{:?}",
        got.refusals
    );
}

#[test]
fn e4_09_a_failing_api_call_fails_the_whole_run() {
    let _serial = serial();
    let fake = good("rel-e4-09");
    std::fs::remove_file(
        fake.dir
            .join("api")
            .join(key(&format!("repos/{SLUG}/compare/{COMMIT}...main"))),
    )
    .expect("rm");
    let err = fake.run().expect_err("no partial index");
    assert!(err.contains("compare"), "{err}");
    let fake = Fake::new("rel-e4-09b");
    assert!(fake.run().is_err(), "no listing");
}

#[test]
fn e4_10_a_repo_outside_the_org_is_an_error() {
    let _serial = serial();
    let fake = Fake::new("rel-e4-10");
    for bad in [
        "Evil/fs-lib-a",
        "FreeSynergy-Net/..",
        "FreeSynergy-Net/a/b",
        "FreeSynergy-Net/a%2fb",
        "FreeSynergy-Net/",
    ] {
        fake.org(&json!([repo(bad, false, false)]));
        assert!(
            fake.run().expect_err("outside").contains("not a repo"),
            "{bad}"
        );
    }
}

#[test]
fn e4_11_a_release_with_two_crates_takes_the_earliest_time_and_one_run() {
    let _serial = serial();
    let fake = good("rel-e4-11");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([
                asset_entry(5, "fs-lib-a-0.1.0.crate", 12),
                asset_entry(6, "fs-lib-b-0.1.0.crate", 12)
            ])
        )]),
    );
    fake.asset(SLUG, 6, "fs-lib-b-0.1.0.crate", "crate bytes 2", 12);
    let got = fake.run().expect("run");
    let [release] = got.releases.as_slice() else {
        panic!("{:?}", got.refusals)
    };
    assert_eq!(release.assets.len(), 2);
    assert_eq!(release.attested_at, TIME, "the earliest of the two");
    assert_eq!(release.assets[1].attested_at, TIME + 60);
    assert!(release.assets.iter().all(|a| a.run_uri == RUN));
}

#[test]
fn e4_12_an_unattested_asset_is_refused_and_the_attested_one_stays() {
    let _serial = serial();
    let fake = good("rel-e4-12");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            false,
            &json!([
                asset_entry(5, "fs-lib-a-0.1.0.crate", 12),
                asset_entry(6, "fs-lib-b-0.1.0.crate", 12)
            ])
        )]),
    );
    fake.put(&format!("repos/{SLUG}/releases/assets/6"), "crate bytes 2");
    let got = fake.run().expect("run");
    assert_eq!(got.releases[0].assets.len(), 1);
    assert!(
        got.refusals.iter().any(|r| r.what.contains("fs-lib-b")),
        "{:?}",
        got.refusals
    );
}

/// A release shaped like `actions/library-release/release.sh` makes it: published as a GitHub pre-release (working versions).
#[test]
fn e4_13_a_github_prerelease_flag_decides_nothing_but_a_semver_prerelease_version_does() {
    let _serial = serial();
    let fake = good("rel-e4-13");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0",
            false,
            true,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
        )]),
    );
    let got = fake.run().expect("run");
    assert_eq!(got.releases.len(), 1, "{:?}", got.refusals);
    let fake = good("rel-e4-13b");
    fake.releases(
        SLUG,
        &json!([release(
            "v0.1.0-rc.1",
            false,
            true,
            &json!([asset_entry(5, "fs-lib-a-0.1.0-rc.1.crate", 12)])
        )]),
    );
    refused(&fake, "SemVer pre-release");
}

#[test]
fn e4_14_a_per_crate_tag_is_accepted_for_that_crate_only_and_the_real_tag_name_is_attested() {
    let _serial = serial();
    let tag = "fs-lib-a-v0.1.0";
    let fake = good("rel-e4-14");
    *fake.ref_tag.borrow_mut() = Some(tag.into());
    fake.asset(SLUG, 5, "fs-lib-a-0.1.0.crate", "crate bytes 1", 11);
    fake.releases(
        SLUG,
        &json!([release(
            tag,
            false,
            true,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
        )]),
    );
    fake.tag(SLUG, tag, "tag", "ahead");
    let got = fake.run().expect("run");
    let [rel] = got.releases.as_slice() else {
        panic!("{:?}", got.refusals)
    };
    assert_eq!(rel.tag, tag);
    // another crate in the release of a per-crate tag is refused
    let fake = good("rel-e4-14b");
    *fake.ref_tag.borrow_mut() = Some(tag.into());
    fake.asset(SLUG, 5, "fs-lib-a-0.1.0.crate", "crate bytes 1", 11);
    fake.releases(
        SLUG,
        &json!([release(
            tag,
            false,
            true,
            &json!([
                asset_entry(5, "fs-lib-a-0.1.0.crate", 12),
                asset_entry(6, "fs-lib-b-0.1.0.crate", 12)
            ])
        )]),
    );
    fake.tag(SLUG, tag, "tag", "ahead");
    fake.asset(SLUG, 6, "fs-lib-b-0.1.0.crate", "crate bytes 2", 12);
    let got = fake.run().expect("run");
    assert_eq!(got.releases[0].assets.len(), 1);
    assert!(
        got.refusals.iter().any(|r| r.what.contains("fs-lib-b")),
        "{:?}",
        got.refusals
    );
    // the attestation of a per-crate tag that names `refs/tags/v0.1.0` (a rebuilt ref) is refused
    let fake = good("rel-e4-14c");
    fake.releases(
        SLUG,
        &json!([release(
            tag,
            false,
            true,
            &json!([asset_entry(5, "fs-lib-a-0.1.0.crate", 12)])
        )]),
    );
    fake.tag(SLUG, tag, "tag", "ahead");
    refused(&fake, "source ref");
}
