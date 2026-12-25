//! Pattern: none (test). The gate `crate-names`: keyword rule, program exemption, old-use rule, baseline that only shrinks; each with a counter-check.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use super::{check, compare_lists, Data};

fn data(baseline: &str) -> Data {
    Data {
        keywords: vec!["fs-kernel-".into(), "fs-lib-".into()],
        exempt: BTreeSet::from(["capnp-compiler".to_string()]),
        frozen: BTreeSet::from(["fs-old-program".to_string()]),
        retired: BTreeMap::from([("fs-types".to_string(), "fs-kernel-types".to_string())]),
        baseline_text: baseline.to_string(),
    }
}

/// No finding (a helper, so the tests do not assert emptiness on a collection directly).
fn none(v: &[String]) -> bool {
    v.is_empty()
}

fn clean(r: Result<super::Report, String>) -> bool {
    none(&r.unwrap().findings)
}

fn manifest(root: &Path, dir: &str, text: &str) {
    fs::create_dir_all(root.join(dir)).unwrap();
    fs::write(root.join(dir).join("Cargo.toml"), text).unwrap();
}

#[test]
fn a_bare_crate_name_is_red_in_a_library_and_green_in_a_program_or_when_exempt() {
    let t = tempfile::tempdir().unwrap();
    manifest(t.path(), "a", "[package]\nname = \"fs-tally\"\n");
    manifest(t.path(), "b", "[package]\nname = \"fs-lib-tally\"\n");
    manifest(t.path(), "c", "[package]\nname = \"capnp-compiler\"\n");
    let r = check(t.path(), "fs-lib-tally", &data("")).unwrap();
    assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
    assert!(r.findings[0].contains("fs-tally"));
    // counter: a program repo may carry bare names
    fs::write(t.path().join("scaffold.toml"), "[program]\nname = \"x\"\n").unwrap();
    assert!(clean(check(t.path(), "fs-tally", &data(""))));
}

#[test]
fn a_new_use_of_an_old_name_is_red_in_every_dependency_table_and_through_package_alias() {
    let t = tempfile::tempdir().unwrap();
    manifest(
        t.path(),
        "a",
        "[package]\nname = \"fs-lib-x\"\n[dependencies]\nfs-types = \"1\"\n",
    );
    manifest(t.path(), "b", "[package]\nname = \"fs-lib-y\"\n[dev-dependencies]\nt = { package = \"fs-types\", version = \"1\" }\n");
    manifest(
        t.path(),
        "c",
        "[package]\nname = \"fs-lib-z\"\n[target.'cfg(unix)'.dependencies]\nfs-types = \"1\"\n",
    );
    manifest(
        t.path(),
        "d",
        "[package]\nname = \"fs-lib-w\"\n[dependencies]\nfs-kernel-types = \"1\"\n",
    );
    let r = check(t.path(), "fs-lib-x", &data("")).unwrap();
    assert_eq!(r.current.len(), 3, "{:?}", r.current);
    assert!(r.findings.iter().all(|f| f.contains("fs-kernel-types")));
}

#[test]
fn the_pointer_crate_itself_and_a_frozen_repo_may_name_the_old_crate() {
    let t = tempfile::tempdir().unwrap();
    manifest(t.path(), "p", "[package]\nname = \"fs-types\"\n[dependencies]\nfs-types = \"1\"\nfs-kernel-types = \"1\"\n");
    assert!(clean(check(t.path(), "fs-kernel-types", &data(""))));
    // counter: the old crate that is NOT yet renamed is no pointer (it has no dependency on its new name): bare name and no exemption
    let v = tempfile::tempdir().unwrap();
    manifest(v.path(), "p", "[package]\nname = \"fs-types\"\n");
    assert_eq!(
        check(v.path(), "fs-kernel-types", &data(""))
            .unwrap()
            .findings
            .len(),
        1
    );
    let u = tempfile::tempdir().unwrap();
    manifest(
        u.path(),
        "a",
        "[package]\nname = \"fs-lib-x\"\n[dependencies]\nfs-types = \"1\"\n",
    );
    assert!(clean(check(u.path(), "fs-old-program", &data(""))));
    assert!(!clean(check(u.path(), "fs-lib-x", &data(""))));
}

#[test]
fn a_pointer_member_is_exempt_only_through_the_retired_list() {
    // the generated member (path + version + registry dependency on the new crate): green, its old name is in the retired list
    let member = "[package]\nname = \"fs-types\"\nversion.workspace = true\n[dependencies]\nfs-kernel-types = { path = \"../../../crates/fs-types\", version = \"0.1.11\", registry = \"freesynergy\" }\n";
    let t = tempfile::tempdir().unwrap();
    manifest(t.path(), "crates/pointers/fs-types", member);
    assert!(clean(check(t.path(), "fs-kernel-types", &data(""))));
    // counter: the same shape under a bare old name that is NOT in the retired list is red (no hard-coded pointer flag)
    let u = tempfile::tempdir().unwrap();
    manifest(
        u.path(),
        "crates/pointers/fs-bare",
        &member.replace("\"fs-types\"", "\"fs-bare\""),
    );
    assert_eq!(
        check(u.path(), "fs-kernel-types", &data(""))
            .unwrap()
            .findings
            .len(),
        1
    );
}

#[test]
fn old_stock_is_green_a_fixed_line_is_stale_and_a_new_break_is_red() {
    let t = tempfile::tempdir().unwrap();
    manifest(t.path(), "a", "[package]\nname = \"fs-tally\"\n");
    let base = "keyword\tfs-lib-tally\tfs-tally\n";
    assert!(clean(check(t.path(), "fs-lib-tally", &data(base))));
    // the stock of ANOTHER repo is no stock of this one
    let other = check(t.path(), "fs-lib-other", &data(base)).unwrap();
    assert!(
        other.findings.len() == 1 && other.findings[0].contains("red: [crate-names] `fs-tally`"),
        "{:?}",
        other.findings
    );
    // fixed: the line is stale (the list only shrinks)
    manifest(t.path(), "a", "[package]\nname = \"fs-lib-tally\"\n");
    let r = check(t.path(), "fs-lib-tally", &data(base)).unwrap();
    assert!(
        r.findings.len() == 1 && r.findings[0].contains("stale"),
        "{:?}",
        r.findings
    );
}

#[test]
fn the_baseline_may_not_grow_against_origin_main() {
    let old = "keyword\tr\ta\n";
    assert!(none(&compare_lists(old, old).unwrap()));
    assert!(none(&compare_lists(old, "").unwrap()));
    assert_eq!(
        compare_lists(old, "keyword\tr\ta\nkeyword\tr\tb\n")
            .unwrap()
            .len(),
        1
    );
    assert!(compare_lists(old, "bad line").is_err());
}

#[test]
fn an_old_use_follows_its_moved_manifest_but_a_second_manifest_is_a_new_break() {
    let old = "old-use\tr\tcrates/a/Cargo.toml fs-types\n";
    // the same use in a new place (a crate cut moved the manifest): the same break
    assert!(none(
        &compare_lists(old, "old-use\tr\tcrates/b/Cargo.toml fs-types\n").unwrap()
    ));
    // a second manifest that newly uses the old crate raises the count: red
    assert_eq!(
        compare_lists(
            old,
            "old-use\tr\tcrates/a/Cargo.toml fs-types\nold-use\tr\tcrates/b/Cargo.toml fs-types\n"
        )
        .unwrap()
        .len(),
        1
    );
    // another old crate, or the same one in another repo, is new
    assert_eq!(
        compare_lists(old, "old-use\tr\tcrates/b/Cargo.toml fs-records\n")
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        compare_lists(old, "old-use\tq\tcrates/b/Cargo.toml fs-types\n")
            .unwrap()
            .len(),
        1
    );
    // a keyword line is still compared exactly
    assert_eq!(
        compare_lists("keyword\tr\ta\n", "keyword\tq\ta\n")
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_swap_between_two_manifests_passes_the_ratchet() {
    // KNOWN LIMIT: A drops the old crate, B newly takes it, the baseline line is re-pathed: equal count, nothing red
    let old = "old-use\tr\tcrates/a/Cargo.toml fs-types\n";
    assert!(none(
        &compare_lists(old, "old-use\tr\tcrates/b/Cargo.toml fs-types\n").unwrap()
    ));
}

#[test]
fn fixtures_and_target_folders_are_not_scanned() {
    let t = tempfile::tempdir().unwrap();
    manifest(
        t.path(),
        "tests/fixtures/x",
        "[package]\nname = \"fs-bare\"\n",
    );
    manifest(t.path(), "target/y", "[package]\nname = \"fs-bare\"\n");
    assert!(clean(check(t.path(), "fs-lib-z", &data(""))));
}

/// A data folder with the three files of the gate and a wave list of ONE row (`drop` = its drop release).
fn data_dir_with_wave_row(drop: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    for f in [
        "crate-names.toml",
        "retired-crate-names.tsv",
        "crate-names-baseline.tsv",
    ] {
        let from = real.join(f);
        if from.exists() {
            fs::copy(from, d.path().join(f)).unwrap();
        }
    }
    let row = format!(
        "[[retired]]\nold = \"fs-wave-old\"\nnew = [\"fs-lib-wave-new\"]\nrepo = \"fs-wave-old\"\npublished = true\ndrop_release = \"{drop}\"\n"
    );
    fs::write(d.path().join("retired-names-wave.toml"), row).unwrap();
    d
}

#[test]
fn a_repo_that_depends_on_an_open_wave_name_stays_green_and_turns_red_when_the_row_names_a_release()
{
    let t = tempfile::tempdir().unwrap();
    manifest(
        t.path(),
        "a",
        "[package]\nname = \"fs-lib-user\"\n[dependencies]\nfs-wave-old = \"1\"\n",
    );
    let open = Data::load(data_dir_with_wave_row("open").path()).unwrap();
    assert!(
        clean(check(t.path(), "fs-lib-user", &open)),
        "an open row is not due"
    );
    let due = Data::load(data_dir_with_wave_row("fs-wave-old@1.0.0").path()).unwrap();
    let r = check(t.path(), "fs-lib-user", &due).unwrap();
    assert!(
        r.findings.iter().any(|f| f.contains("fs-wave-old")),
        "a row with a release is due: {:?}",
        r.findings
    );
}
