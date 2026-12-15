//! Pattern: Parameter Object (`[ci] release` of the manifest is the one value of the fs-release state) + Template Method (the generator fills the same templates with it; deviation: the steps are slots, no subclasses).
//! The pin is a value of the program, not a constant of the tool: the generator writes `@<sha>` of the manifest, the data job installs the tool from the same `<sha>`, so the drift check is an exact comparison. The value is mandatory (`ci-release-missing`).
mod support;
use fs_blueprint::cli::run;
use fs_blueprint::emit::skeleton::DEFAULT_RELEASE;
use fs_blueprint::{check_source, Blueprint, FileCatalog, Rules};
use std::path::{Path, PathBuf};
use support::{generate, FakeCatalog, FakeView};

const PROBE: &str = include_str!("data/probe/scaffold.toml");
const OTHER: &str = "0123456789abcdef0123456789abcdef01234567";

fn probe_release() -> String {
    Blueprint::from_toml(PROBE).unwrap().ci.unwrap().release
}

fn with_ci(release: &str) -> String {
    PROBE.replacen(&probe_release(), release, 1)
}

fn without_ci(text: &str) -> String {
    let at = text.find("[ci]\n").expect("a [ci] table");
    let end = text[at..].find("\n\n").map_or(text.len(), |i| at + i + 2);
    format!("{}{}", &text[..at], &text[end..])
}

fn file(text: &str, path: &str) -> String {
    let bp = Blueprint::from_toml(text).unwrap();
    generate(&bp, &FakeCatalog)
        .unwrap()
        .into_iter()
        .find(|a| a.path == path)
        .unwrap_or_else(|| panic!("no {path}"))
        .content
}

fn errors(text: &str) -> Vec<String> {
    check_source(
        text,
        &FileCatalog::builtin(),
        &FakeView::standard().with_talk(),
        &Rules::projekt(),
    )
    .errors
    .iter()
    .map(ToString::to_string)
    .collect()
}

#[test]
fn the_release_of_the_manifest_is_the_pin_in_every_generated_line() {
    for p in [
        ".github/workflows/check.yml",
        ".github/workflows/windows.yml",
    ] {
        let t = file(&with_ci(OTHER), p);
        assert!(
            !t.contains(&probe_release()),
            "{p}: the old value stayed: {t}"
        );
        for line in t.lines().filter(|l| l.contains("/fs-release")) {
            assert!(
                line.contains("FreeSynergy-Net/fs-tool-release"),
                "{p}: wrong org: {line}"
            );
            assert!(
                line.ends_with(OTHER) || line.contains(&format!("--rev {OTHER} ")),
                "{p}: {line}"
            );
        }
    }
    // the data job installs the tool from the very value the callers are pinned to
    let w = file(&with_ci(OTHER), ".github/workflows/windows.yml");
    assert!(w.contains(&format!("--rev {OTHER} --locked")), "{w}");
}

#[test]
fn the_generator_has_no_silent_default_a_manifest_without_the_release_is_refused() {
    let text = without_ci(PROBE);
    assert!(!text.contains("[ci]"), "{text}");
    assert!(errors(&text)
        .iter()
        .any(|e| e.starts_with("ci-release-missing")));
    let bp = Blueprint::from_toml(&text).unwrap();
    let err = generate(&bp, &FakeCatalog).expect_err("no release, no files");
    assert!(err.to_string().starts_with("ci-release-missing"), "{err}");
}

#[test]
fn only_a_full_lower_case_sha_is_a_release() {
    for bad in [
        "",
        "v0.0.18",
        "main",
        "0123456789abcdef0123456789abcdef0123456",
        "0123456789abcdef0123456789abcdef012345678",
        "0123456789ABCDEF0123456789abcdef01234567",
        "0123456789abcdef0123456789abcdef0123456g",
    ] {
        assert!(
            errors(&with_ci(bad)).contains(&format!("ci-release-invalid{{found={bad}}}")),
            "{bad:?}"
        );
    }
    assert!(!errors(&with_ci(OTHER))
        .iter()
        .any(|e| e.starts_with("ci-release")));
}

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/repos/ok")
}

fn cli(words: &[&str]) -> (i32, String) {
    let words: Vec<String> = words.iter().map(|w| (*w).to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&words, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap() + &String::from_utf8(err).unwrap(),
    )
}

/// A source folder (manifest + forms) and the program folder `new` makes from it.
fn new_with(name: &str, manifest: &str, extra: &[&str]) -> (i32, String, PathBuf) {
    let base =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ci-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (src, dir) = (base.join("src"), base.join("out"));
    std::fs::create_dir_all(src.join("forms")).unwrap();
    std::fs::write(src.join("scaffold.toml"), manifest).unwrap();
    std::fs::copy(
        example().join("forms/demo.toml"),
        src.join("forms/demo.toml"),
    )
    .unwrap();
    let mut words = vec![
        "new".to_string(),
        src.join("scaffold.toml").to_string_lossy().into_owned(),
        "--out".to_string(),
        dir.to_string_lossy().into_owned(),
    ];
    words.extend(extra.iter().map(|w| (*w).to_string()));
    let refs: Vec<&str> = words.iter().map(String::as_str).collect();
    let (code, out) = cli(&refs);
    (code, out, dir)
}

fn manifest() -> String {
    without_ci(&std::fs::read_to_string(example().join("scaffold.toml")).unwrap())
}

#[test]
fn new_writes_the_start_value_into_the_copy_in_the_canonical_place_and_the_drift_check_is_exact() {
    let (code, out, dir) = new_with("start", &manifest(), &[]);
    assert_eq!(code, 0, "{out}");
    let written = std::fs::read_to_string(dir.join("scaffold.toml")).unwrap();
    assert!(
        written.contains(&format!("[ci]\nrelease = \"{DEFAULT_RELEASE}\"\n")),
        "{written}"
    );
    // the canonical place (after [contract], before the first [[module]]), so `fmt --check` is green
    let (code, out) = cli(&[
        "fmt",
        &dir.join("scaffold.toml").to_string_lossy(),
        "--check",
    ]);
    assert_eq!(code, 0, "fmt --check on what `new` wrote: {out}");
    let (code, out) = cli(&[
        "check",
        "--repo",
        &dir.to_string_lossy(),
        "--drift",
        "--offline",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("generated-changed"), "{out}");
}

#[test]
fn new_release_writes_that_value_and_the_generated_files_follow_it() {
    let (code, out, dir) = new_with("flag", &manifest(), &["--release", OTHER]);
    assert_eq!(code, 0, "{out}");
    let written = std::fs::read_to_string(dir.join("scaffold.toml")).unwrap();
    assert!(
        written.contains(&format!("release = \"{OTHER}\"")),
        "{written}"
    );
    let w = std::fs::read_to_string(dir.join(".github/workflows/windows.yml")).unwrap();
    assert!(w.contains(&format!("--rev {OTHER} --locked")), "{w}");
    assert!(!w.contains(DEFAULT_RELEASE), "{w}");
    let (code, out) = cli(&[
        "check",
        "--repo",
        &dir.to_string_lossy(),
        "--drift",
        "--offline",
    ]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn changing_the_release_in_the_manifest_alone_is_drift_without_any_exception() {
    let (_, _, dir) = new_with("drift", &manifest(), &["--release", OTHER]);
    let p = dir.join("scaffold.toml");
    let t = std::fs::read_to_string(&p).unwrap();
    std::fs::write(&p, t.replace(OTHER, DEFAULT_RELEASE)).unwrap();
    let (code, out) = cli(&[
        "check",
        "--repo",
        &dir.to_string_lossy(),
        "--drift",
        "--offline",
    ]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("generated-changed"), "{out}");
}

#[test]
fn new_refuses_a_release_flag_that_contradicts_the_manifest_and_a_bad_one() {
    let with_other = with_ci_of(&manifest(), OTHER);
    let (code, out, _) = new_with("clash", &with_other, &["--release", DEFAULT_RELEASE]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("differs from [ci] release"), "{out}");
    let (code, out, _) = new_with("bad", &manifest(), &["--release", "v0.0.18"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("ci-release-invalid"), "{out}");
}

fn with_ci_of(text: &str, release: &str) -> String {
    text.replacen(
        "[[module]]",
        &format!("[ci]\nrelease = \"{release}\"\n\n[[module]]"),
        1,
    )
}

#[test]
fn a_manifest_that_has_the_value_is_copied_as_it_is() {
    let m = with_ci_of(&manifest(), OTHER);
    let (code, out, dir) = new_with("keep", &m, &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        std::fs::read_to_string(dir.join("scaffold.toml")).unwrap(),
        m
    );
}
