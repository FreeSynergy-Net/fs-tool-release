//! Pattern: none (integration test: the library release plan on a fixture workspace; no GitHub, no network). Kit rows of R1:
//! only the publishable crates are selected, `cargo package --workspace --locked` verifies them together, the security list is data, a repo without a tracked
//! Cargo.lock is RED.

mod support;

use std::fs;
use std::path::Path;

use fs_crate_index::library_plan::{plan, LibraryPlanArgs, Listed};
use support::{ok, run};

const LISTED: &str = include_str!("fixtures/FIXTURE-security-list.toml");
const REPO: &str = "fx-plain-repo";

fn fixture(dir: &Path, track_lock: bool) {
    let w = |p: &str, t: &str| {
        fs::create_dir_all(dir.join(p).parent().unwrap()).unwrap();
        fs::write(dir.join(p), t).unwrap();
    };
    w(
        "Cargo.toml",
        "[workspace]\nresolver = \"2\"\nmembers = [\"fx-base\", \"fx-top\", \"fx-internal\"]\n",
    );
    let pkg = |name: &str, extra: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\ndescription = \"fixture\"\nlicense = \"MIT\"\n{extra}\n")
    };
    w("fx-base/Cargo.toml", &pkg("fx-base", ""));
    w("fx-base/src/lib.rs", "pub fn base() -> u32 { 1 }\n");
    w(
        "fx-top/Cargo.toml",
        &format!(
            "{}[dependencies]\nfx-base = {{ path = \"../fx-base\", version = \"0.1.0\" }}\n",
            pkg("fx-top", "")
        ),
    );
    w(
        "fx-top/src/lib.rs",
        "pub fn top() -> u32 { fx_base::base() + 1 }\n",
    );
    w(
        "fx-internal/Cargo.toml",
        &pkg("fx-internal", "publish = false"),
    );
    w("fx-internal/src/lib.rs", "");
    w("listed.toml", LISTED);
    ok(&run(dir, "git", &["init", "-q", "-b", "main"], &[]));
    ok(&run(dir, "cargo", &["generate-lockfile", "--offline"], &[]));
    ok(&run(dir, "git", &["add", "."], &[]));
    if !track_lock {
        ok(&run(
            dir,
            "git",
            &["rm", "-q", "--cached", "Cargo.lock"],
            &[],
        ));
    }
    ok(&run(dir, "git", &["commit", "-q", "-m", "fixture"], &[]));
}

fn tmp() -> tempfile::TempDir {
    match std::env::var("TEST_TMPDIR") {
        Ok(d) => tempfile::Builder::new()
            .prefix("lp-")
            .tempdir_in(d)
            .unwrap(),
        Err(_) => tempfile::tempdir().unwrap(),
    }
}

fn args(dir: &Path) -> LibraryPlanArgs {
    LibraryPlanArgs {
        workspace: dir.into(),
        listed: dir.join("listed.toml"),
        repo: REPO.into(),
        tag: "v0.1.0".into(),
        only: Vec::new(),
    }
}

#[test]
fn only_the_publishable_crates_are_selected_and_the_security_list_is_read_from_data() {
    let t = tmp();
    fixture(t.path(), true);
    let v = plan(&args(t.path())).unwrap();
    let names: Vec<&str> = v["crates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["fx-base", "fx-top"],
        "the publish = false crate is not selected"
    );
    assert_eq!(v["excluded"], serde_json::json!(["fx-internal"]));
    assert_eq!(v["crates"][0]["listed"], false);
    assert_eq!(v["crates"][1]["listed"], true, "fx-top is on the data list");
}

#[test]
fn cargo_package_workspace_locked_verifies_the_siblings_together() {
    let t = tmp();
    fixture(t.path(), true);
    let target = t.path().join("pkg-target");
    let o = run(
        t.path(),
        "cargo",
        &[
            "package",
            "--workspace",
            "--locked",
            "--exclude",
            "fx-internal",
            "--target-dir",
            target.to_str().unwrap(),
        ],
        &[],
    );
    ok(&o);
    let d = target.join("package");
    assert!(d.join("fx-base-0.1.0.crate").is_file() && d.join("fx-top-0.1.0.crate").is_file());
    assert!(
        !d.join("fx-internal-0.1.0.crate").exists(),
        "publish = false is never packaged"
    );
}

#[test]
fn a_repo_without_a_tracked_lock_is_red() {
    let t = tmp();
    fixture(t.path(), false);
    let e = format!("{:#}", plan(&args(t.path())).unwrap_err());
    assert!(e.contains("no tracked Cargo.lock"), "{e}");
}

#[test]
fn the_list_matches_prefix_crate_and_repo_rows() {
    let l = Listed::parse(LISTED, REPO);
    assert!(l.closed_reason().is_none());
    assert!(l.contains("fx-sec-door"), "prefix match");
    assert!(l.contains("fx-top"), "crate match");
    assert!(
        !l.contains("fx-base") && !l.contains("xfx-sec-door"),
        "unlisted"
    );
    let r = Listed::parse(LISTED, "fx-listed-repo");
    assert!(
        r.contains("fx-base") && r.contains("any-name-at-all"),
        "repo match lists every crate of the repo, whatever its name"
    );
}

#[test]
fn an_empty_broken_or_missing_list_lists_every_crate() {
    for (what, l) in [
        ("empty file", Listed::parse("", REPO)),
        (
            "no approval rule",
            Listed::parse("changed_by = \"x\"\n", REPO),
        ),
        (
            "broken TOML",
            Listed::parse("[[approval.prefix\nname =", REPO),
        ),
        (
            "missing file",
            Listed::load(Path::new("/nonexistent/security-list.toml"), REPO),
        ),
    ] {
        assert!(
            l.closed_reason().is_some(),
            "{what}: fail closed with a reason"
        );
        assert!(
            l.contains("fx-base") && l.contains("anything"),
            "{what}: every crate is listed"
        );
    }
}

#[test]
fn the_plan_of_a_listed_repo_lists_every_crate() {
    let t = tmp();
    fixture(t.path(), true);
    let mut a = args(t.path());
    a.repo = "fx-listed-repo".into();
    let v = plan(&a).unwrap();
    assert_eq!(v["crates"][0]["listed"], true);
    assert_eq!(v["crates"][1]["listed"], true);
    a.listed = t.path().join("missing.toml");
    let v = plan(&a).unwrap();
    assert_eq!(
        v["crates"][0]["listed"], true,
        "a missing list fails closed in the plan"
    );
}

#[test]
fn a_crate_name_input_is_checked_against_cargo_metadata() {
    let t = tmp();
    fixture(t.path(), true);
    let mut a = args(t.path());
    a.only = vec!["fx-top".into()];
    let v = plan(&a).unwrap();
    assert_eq!(v["crates"].as_array().unwrap().len(), 1);
    assert_eq!(v["excluded"], serde_json::json!(["fx-base", "fx-internal"]));
    for bad in ["fx-internal", "no-such-crate", "../etc/passwd"] {
        a.only = vec![bad.into()];
        let e = format!("{:#}", plan(&a).unwrap_err());
        assert!(e.contains("not a publishable crate"), "{bad}: {e}");
    }
}

/// fx-top moves to 0.2.0 (the tag), fx-base stays unchanged at 0.1.0.
fn bump_top(dir: &Path) {
    let p = dir.join("fx-top/Cargo.toml");
    let t = fs::read_to_string(&p).unwrap();
    fs::write(
        &p,
        t.replacen("version = \"0.1.0\"", "version = \"0.2.0\"", 1),
    )
    .unwrap();
    ok(&run(dir, "cargo", &["generate-lockfile", "--offline"], &[]));
    ok(&run(dir, "git", &["commit", "-qam", "bump"], &[]));
}

#[test]
fn a_member_at_another_version_than_the_tag_is_red() {
    let t = tmp();
    fixture(t.path(), true);
    bump_top(t.path());
    let mut a = args(t.path());
    a.tag = "v0.2.0".into();
    let e = format!("{:#}", plan(&a).unwrap_err());
    assert!(
        e.contains("fx-base") && e.contains("0.1.0") && e.contains("v0.2.0"),
        "{e}"
    );
    assert!(
        plan(&args(t.path())).is_err(),
        "tag v0.1.0: fx-top at 0.2.0 is refused too"
    );
}

#[test]
fn the_unchanged_crate_left_out_by_crates_or_publish_false_is_green() {
    let t = tmp();
    fixture(t.path(), true);
    bump_top(t.path());
    let mut a = args(t.path());
    a.tag = "v0.2.0".into();
    a.only = vec!["fx-top".into()];
    let v = plan(&a).unwrap();
    assert_eq!(v["crates"].as_array().unwrap().len(), 1);
    assert_eq!(v["crates"][0]["name"], "fx-top");
    assert!(v["excluded"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n == "fx-base"));
    // publish = false on the unchanged crate
    let manifest = t.path().join("fx-base/Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, format!("{text}publish = false\n")).unwrap();
    a.only = Vec::new();
    let v = plan(&a).unwrap();
    assert_eq!(v["crates"].as_array().unwrap().len(), 1);
}

fn names(v: &serde_json::Value) -> Vec<String> {
    v["crates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect()
}

/// The per-crate tag `<crate>-vX.Y.Z` plans ONLY that crate (its siblings go to `excluded`), at its own version.
#[test]
fn a_per_crate_tag_plans_only_its_crate() {
    let t = tmp();
    fixture(t.path(), true);
    let mut a = args(t.path());
    a.tag = "fx-base-v0.1.0".into();
    let v = plan(&a).unwrap();
    assert_eq!(names(&v), ["fx-base"]);
    let ex = v["excluded"].to_string();
    assert!(ex.contains("fx-top") && ex.contains("fx-internal"), "{ex}");
}

/// The crate of the tag is matched EXACTLY: a name that is only a prefix of a crate, or a crate that is no publishable member, is RED (no prefix match).
#[test]
fn a_per_crate_tag_matches_the_crate_name_exactly() {
    let t = tmp();
    fixture(t.path(), true);
    for tag in [
        "fx-v0.1.0",
        "fx-b-v0.1.0",
        "fx-internal-v0.1.0",
        "other-v0.1.0",
    ] {
        let mut a = args(t.path());
        a.tag = tag.into();
        let e = plan(&a).unwrap_err().to_string();
        assert!(e.contains("not a publishable crate"), "{tag}: {e}");
    }
}

/// The version of the tag is the version of THAT crate: another version is RED, and a `--only` naming another crate than the tag's is RED.
#[test]
fn a_per_crate_tag_needs_the_crate_at_its_version_and_no_other_only() {
    let t = tmp();
    fixture(t.path(), true);
    let mut a = args(t.path());
    a.tag = "fx-base-v0.2.0".into();
    assert!(plan(&a).unwrap_err().to_string().contains("version 0.1.0"));
    let mut b = args(t.path());
    b.tag = "fx-base-v0.1.0".into();
    b.only = vec!["fx-top".into()];
    assert!(plan(&b).unwrap_err().to_string().contains("releases only"));
}
