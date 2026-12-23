//! Pattern: Arrange-Act-Assert (head e1: the capped copy and the download with a FAKE `gh` script; the fake is passed by path to the adapter and is
//! never put on a global PATH). Scratch folders are under cargo's target tmp dir, never `/tmp`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use fs_tool_index_generator::{sha256_hex, CrateFiles};
use fs_tool_index_github::{copy_capped, Downloaded, Downloads, Gh, GhDownloader, GhRefusal};

/// Writing a script and starting a process in another thread race (a forked child can still hold the write handle: "text file busy"), so the
/// tests that start a fake `gh` run one at a time.
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    private(&dir);
    dir
}

fn private(#[allow(unused_variables)] dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).expect("chmod");
    }
}

/// A fake `gh`: a shell script whose body is `body` (it answers any `gh api ...`).
fn fake_gh(dir: &Path, body: &str) -> Gh {
    let path = dir.join("gh");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    Gh::at(&path)
}

#[test]
fn d1_a_copy_of_exactly_the_cap_is_fine_and_one_byte_more_is_refused_while_streaming() {
    let data = vec![7u8; 1000];
    let mut sink = Vec::new();
    let done = copy_capped(&mut data.as_slice(), &mut sink, 1000).expect("at the cap");
    assert_eq!(done.size, 1000);
    // an endless source is cut at once: the copy never tries to read it all
    let mut endless = std::io::repeat(7).take(u64::MAX);
    let err = copy_capped(&mut endless, &mut Vec::new(), 1000).expect_err("over the cap");
    assert!(err.contains("more than 1000"), "{err}");
}

#[test]
fn d2_the_digest_is_of_exactly_the_bytes_written() {
    let data = b"some crate bytes".to_vec();
    let mut sink = Vec::new();
    let done = copy_capped(&mut data.as_slice(), &mut sink, 100).expect("copy");
    assert_eq!(sink, data);
    assert_eq!(done.sha256, sha256_hex(&sink));
}

#[test]
fn d3_a_download_is_a_private_file_with_the_streamed_digest() {
    let _serial = serial();
    let dir = scratch("download-d3");
    let gh = fake_gh(&dir, "printf 'hello crate'");
    let got = GhDownloader::new(gh, &dir)
        .fetch("repos/FreeSynergy-Net/r/releases/assets/1", "a-0.1.0.crate")
        .expect("download");
    assert_eq!(std::fs::read(&got.path).expect("file"), b"hello crate");
    assert_eq!(got.sha256, sha256_hex(b"hello crate"));
    assert_eq!(got.size, 11);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&got.path)
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn d4_a_stream_over_the_cap_is_refused_the_child_is_killed_and_no_file_stays() {
    let _serial = serial();
    let dir = scratch("download-d4");
    let gh = fake_gh(&dir, "exec yes");
    let err = GhDownloader::new(gh, &dir)
        .with_cap(4096)
        .fetch("repos/FreeSynergy-Net/x", "big.crate")
        .expect_err("over the cap");
    assert!(err.contains("more than 4096"), "{err}");
    assert!(!dir.join("big.crate").exists());
}

#[test]
fn d5_a_gh_failure_is_refused_and_leaves_no_file() {
    let _serial = serial();
    let dir = scratch("download-d5");
    let gh = fake_gh(&dir, "printf 'partial'; exit 3");
    let err = GhDownloader::new(gh, &dir)
        .fetch("repos/FreeSynergy-Net/x", "a.crate")
        .expect_err("gh failed");
    assert!(err.contains("gh failed"), "{err}");
    assert!(!dir.join("a.crate").exists());
}

#[test]
fn d6_a_file_name_with_a_folder_part_and_an_existing_file_are_refused() {
    let _serial = serial();
    let dir = scratch("download-d6");
    let gh = fake_gh(&dir, "printf 'x'");
    let downloader = GhDownloader::new(gh, &dir);
    for bad in ["../a.crate", "sub/a.crate", "", ".."] {
        assert!(
            downloader.fetch("repos/FreeSynergy-Net/x", bad).is_err(),
            "{bad}"
        );
    }
    assert!(downloader
        .fetch("repos/FreeSynergy-Net/x", "a.crate")
        .is_ok());
    assert!(
        downloader
            .fetch("repos/FreeSynergy-Net/x", "a.crate")
            .is_err(),
        "an existing file is never reused"
    );
}

#[test]
fn d7_production_runs_only_a_gh_at_a_listed_absolute_path() {
    assert_eq!(Gh::production(&[]).expect_err("none"), GhRefusal::NotFound);
    assert!(Gh::production(&["gh", "./gh", "/definitely/not/here/gh"]).is_err());
}

#[test]
fn d8_the_generator_reads_the_bytes_only_when_they_still_hash_to_the_streamed_digest() {
    let _serial = serial();
    let dir = scratch("download-d8");
    let gh = fake_gh(&dir, "printf 'real bytes'");
    let got = GhDownloader::new(gh, &dir)
        .fetch("repos/FreeSynergy-Net/x", "a-0.1.0.crate")
        .expect("download");
    let path = got.path.clone();
    let mut downloads = Downloads::default();
    downloads.0.insert(("a".into(), "0.1.0".into()), got);
    assert_eq!(
        downloads.bytes("a", "0.1.0").as_deref(),
        Some(&b"real bytes"[..])
    );
    // someone changes the file after the digest was taken: the generator gets nothing
    std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("open")
        .write_all(b"other bytes")
        .expect("write");
    assert_eq!(downloads.bytes("a", "0.1.0"), None);
    let _: Option<&Downloaded> = downloads.0.get(&("a".to_string(), "0.1.0".to_string()));
}

#[test]
fn k2_an_api_path_outside_our_org_an_option_or_a_url_is_refused() {
    let dir = scratch("download-k2");
    let gh = fake_gh(&dir, "printf 'x'");
    let downloader = GhDownloader::new(gh, &dir);
    for bad in [
        "-X",
        "--hostname",
        "https://example.invalid/a",
        "repos/Other/x",
        "repos/FreeSynergy-Net/../Other/x",
        "/repos/FreeSynergy-Net/x",
        "repos/FreeSynergy-Net/x y",
    ] {
        assert!(downloader.fetch(bad, "a.crate").is_err(), "{bad}");
    }
    assert!(!dir.join("a.crate").exists());
}

#[test]
fn k1_the_test_double_is_off_in_the_normal_build() {
    let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
        .expect("manifest");
    let table = |name: &str| -> String {
        manifest
            .split("\n[")
            .find(|t| t.starts_with(name))
            .unwrap_or_default()
            .to_string()
    };
    assert!(
        table("features]").contains("default = []"),
        "no default feature"
    );
    assert!(
        !table("dependencies]").contains("test-double"),
        "only dev-dependencies may enable it"
    );
    assert!(table("dev-dependencies]").contains("test-double"));
}

#[test]
fn n1_a_slow_drip_is_killed_at_the_time_limit() {
    let _serial = serial();
    let dir = scratch("download-n1");
    let gh = fake_gh(&dir, "printf a; exec sleep 30");
    let started = std::time::Instant::now();
    let err = GhDownloader::new(gh, &dir)
        .with_time_limit(std::time::Duration::from_millis(500))
        .fetch("repos/FreeSynergy-Net/r/releases/assets/1", "slow.crate")
        .expect_err("too slow");
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    assert!(err.contains("more than"), "{err}");
    assert!(
        !dir.join("slow.crate").exists(),
        "the partial file is removed"
    );
}

#[test]
fn n2_a_percent_in_the_api_path_is_refused() {
    let _serial = serial();
    let dir = scratch("download-n2");
    let gh = fake_gh(&dir, "printf x");
    let err = GhDownloader::new(gh, &dir)
        .fetch("repos/FreeSynergy-Net/r/releases/assets/%2e%2e", "a.crate")
        .expect_err("percent");
    assert!(err.contains("not a path"), "{err}");
}

#[cfg(unix)]
#[test]
fn n3_a_scratch_folder_others_can_enter_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = serial();
    let dir = scratch("download-n3");
    let gh = fake_gh(&dir, "printf x");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let err = GhDownloader::new(gh, &dir)
        .fetch("repos/FreeSynergy-Net/r/releases/assets/1", "a.crate")
        .expect_err("open folder");
    assert!(err.contains("private"), "{err}");
}

#[test]
fn n4_the_download_child_runs_in_the_cleared_environment() {
    let _serial = serial();
    let dir = scratch("download-n4");
    let record = dir.join("env.txt");
    let gh = fake_gh(&dir, &format!("env > {}\nprintf bytes", record.display()));
    std::env::set_var("GH_HOST", "evil.example");
    std::env::set_var("GH_REPO", "evil/repo");
    let outcome =
        GhDownloader::new(gh, &dir).fetch("repos/FreeSynergy-Net/r/releases/assets/1", "a.crate");
    std::env::remove_var("GH_HOST");
    std::env::remove_var("GH_REPO");
    outcome.expect("a download");
    let env = std::fs::read_to_string(record).expect("env");
    assert!(env.lines().any(|l| l == "TZ=UTC"), "{env}");
    assert!(
        !env.contains("GH_HOST") && !env.contains("GH_REPO"),
        "{env}"
    );
}
