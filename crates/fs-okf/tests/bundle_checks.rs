//! Every rule has a failing fixture (a bundle with one bad page) and a passing one (`good`); the old-stock mechanism and the output order are pinned here too.

mod support;

use std::path::{Path, PathBuf};

use fs_okf::checks::body_hash;
use fs_okf::cli::{run, Args, Mode};
use support::{args, fixture};

fn check(bundle: &str) -> (Vec<String>, i32) {
    let o = run(&args(bundle, &fixture("data"), Mode::Check));
    (o.lines, o.code)
}

fn assert_red(bundle: &str, expect: &str) {
    let (lines, code) = check(bundle);
    assert_eq!(code, 1, "{bundle}: {lines:?}");
    assert!(
        lines.iter().any(|l| l.contains(expect)),
        "{bundle}: want `{expect}` in {lines:?}"
    );
}

#[test]
fn good_bundle_is_green() {
    assert_eq!(check("good"), (Vec::new(), 0));
}

#[test]
fn role_pages_are_exempt_from_the_public_text_scan() {
    assert_eq!(check("exempt-role"), (Vec::new(), 0));
}

#[test]
fn ordinary_uses_of_the_words_pass() {
    assert_eq!(check("ordinary-words"), (Vec::new(), 0));
}

#[test]
fn each_rule_has_a_failing_fixture() {
    assert_red("bad-type-present", "rules/notype.md: type-present:");
    assert_red(
        "bad-type-known",
        "rules/language.md: type-known: type `Mystery`",
    );
    assert_red("bad-sources", "rules/language.md: sources:");
    assert_red(
        "bad-links",
        "rules/language.md: links: `missing.md` does not exist",
    );
    assert_red(
        "bad-index",
        "rules/index.md: index-lists: does not list `rules/language.md`",
    );
    assert_red("bad-hash", "gen/repo-one.md: generated-hash:");
    assert_red("bad-interim", "gen/repo-one.md: generated-interim:");
    assert_red("bad-duplicate-key", "rules/language.md: frontmatter:");
    assert_red(
        "bad-roles",
        "rules/language.md: public-text-roles: advisor 2, controller c3",
    );
    assert_red(
        "bad-models",
        "rules/language.md: public-text-models: claude opus",
    );
    assert_red(
        "bad-sessions",
        "rules/language.md: public-text-sessions: freesynergy-b9",
    );
    assert_red("bad-paths", "rules/language.md: public-text-paths:");
    assert_red(
        "bad-paths",
        "rules/language.md: public-text-addresses: a@b.com",
    );
    assert_red(
        "bad-german",
        "rules/language.md: public-text-german: weiter",
    );
}

/// The bad file name is made at run time: a German name committed to the repo would turn the English-names gate red.
#[test]
fn a_german_file_name_is_refused() {
    let dir = tempfile::tempdir().expect("temp dir");
    copy_tree(&fixture("bad-file-name"), dir.path());
    std::fs::write(dir.path().join("rules").join("pruefen.png"), b"").expect("write");
    let o = run(&Args {
        knowledge: dir.path().to_path_buf(),
        data: fixture("data"),
        mode: Mode::Check,
    });
    assert_eq!(o.code, 1, "{:?}", o.lines);
    assert!(
        o.lines
            .iter()
            .any(|l| l
                .contains("rules/pruefen.png: english-names: German word in the name: pruefen")),
        "{:?}",
        o.lines
    );
}

fn copy_tree(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            std::fs::create_dir_all(&target).expect("mkdir");
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

#[test]
fn a_hash_mismatch_names_the_regenerate_command() {
    let (lines, _) = check("bad-hash");
    assert!(
        lines.iter().any(|l| l.contains("fs-okf generate")),
        "{lines:?}"
    );
}

#[test]
fn duplicate_keys_in_the_frontmatter_are_refused() {
    let (lines, _) = check("bad-duplicate-key");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("frontmatter does not parse")),
        "{lines:?}"
    );
}

#[test]
fn the_body_hash_is_stable_and_prefixed() {
    assert_eq!(
        body_hash(""),
        "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn output_is_sorted_and_the_same_every_run() {
    let (first, _) = check("bad-paths");
    let (second, _) = check("bad-paths");
    assert_eq!(first, second);
    let mut sorted = first.clone();
    sorted.sort();
    assert_eq!(first, sorted);
}

#[test]
fn missing_data_is_a_run_error_not_green() {
    let o = run(&args(
        "good",
        Path::new("/nonexistent-data-dir"),
        Mode::Check,
    ));
    assert_eq!(o.code, 2);
}

#[test]
fn arguments_are_parsed() {
    let a = Args::parse(&[
        "check".into(),
        "k".into(),
        "--data".into(),
        "d".into(),
        "--list-old-stock".into(),
    ])
    .expect("args");
    assert_eq!(
        (a.knowledge, a.data, a.mode),
        (PathBuf::from("k"), PathBuf::from("d"), Mode::ListOldStock)
    );
    assert!(Args::parse(&["generate".into()]).is_err());
}
