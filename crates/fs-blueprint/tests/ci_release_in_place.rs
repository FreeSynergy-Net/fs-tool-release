//! `new` in the folder of the manifest never writes into it, and the tool `scripts/set-ci-release` writes the value where `fmt` wants it (second half of `ci_release.rs`).
use fs_blueprint::cli::run;
#[cfg(unix)]
use fs_blueprint::Blueprint;
use std::path::{Path, PathBuf};

const OTHER: &str = "0123456789abcdef0123456789abcdef01234567";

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

fn without_ci(text: &str) -> String {
    let at = text.find("[ci]\n").expect("a [ci] table");
    let end = text[at..].find("\n\n").map_or(text.len(), |i| at + i + 2);
    format!("{}{}", &text[..at], &text[end..])
}

fn manifest() -> String {
    without_ci(&std::fs::read_to_string(example().join("scaffold.toml")).unwrap())
}

fn with_ci_of(text: &str, release: &str) -> String {
    text.replacen(
        "[[module]]",
        &format!("[ci]\nrelease = \"{release}\"\n\n[[module]]"),
        1,
    )
}

/// `new` in the folder of the manifest never writes into it: a manifest without `[ci] release` is refused there (the finding names the tool that writes it), `--release` is refused there.
#[test]
fn new_in_place_needs_the_release_in_the_manifest_and_refuses_the_release_flag() {
    let base =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ci-inplace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("forms")).unwrap();
    std::fs::copy(
        example().join("forms/demo.toml"),
        base.join("forms/demo.toml"),
    )
    .unwrap();
    let (m, d) = (
        base.join("scaffold.toml"),
        base.to_string_lossy().into_owned(),
    );
    std::fs::write(&m, manifest()).unwrap();
    let (code, out) = cli(&["new", &m.to_string_lossy(), "--out", &d]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("ci-release-missing"), "{out}");
    assert!(
        out.contains("scripts/set-ci-release ") && out.contains(" ."),
        "{out}"
    );
    assert_eq!(
        std::fs::read_to_string(&m).unwrap(),
        manifest(),
        "the manifest was touched"
    );
    // --release in place is refused even when the manifest has the value
    std::fs::write(&m, with_ci_of(&manifest(), OTHER)).unwrap();
    let (code, out) = cli(&["new", &m.to_string_lossy(), "--out", &d, "--release", OTHER]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("in the folder of the manifest"), "{out}");
    // with the value in the manifest, in place works and the drift check is exact
    let (code, out) = cli(&["new", &m.to_string_lossy(), "--out", &d]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = cli(&["check", "--repo", &d, "--drift", "--offline"]);
    assert_eq!(code, 0, "{out}");
}

/// The tool that writes the value into existing programs (`scripts/set-ci-release` of fs-release) puts the table where `fmt` wants it: `fmt --check` stays green on its result.
#[test]
#[cfg(unix)] // the tool is a bash script of the Linux side (its own self test runs in lint); on a Windows runner `bash` may be the WSL launcher, so the test does not exist there (it is not skipped green)
fn the_tool_set_ci_release_writes_where_fmt_wants_the_table() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/set-ci-release");
    if !script.is_file()
        || std::process::Command::new("bash")
            .arg("-c")
            .arg("true")
            .status()
            .is_err()
    {
        panic!("NICHT-GELAUFEN: scripts/set-ci-release or bash missing; this test never counts as green when it cannot run");
    }
    let base =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ci-tool-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    // a manifest that is canonical except for the missing table: canonical text of the fixture, then the table cut out
    let m = base.join("scaffold.toml");
    std::fs::write(
        &m,
        std::fs::read_to_string(example().join("scaffold.toml")).unwrap(),
    )
    .unwrap();
    let (code, out) = cli(&["fmt", &m.to_string_lossy()]);
    assert_eq!(code, 0, "{out}");
    let canonical = std::fs::read_to_string(&m).unwrap();
    std::fs::write(&m, without_ci(&canonical)).unwrap();
    let st = std::process::Command::new("bash")
        .arg(unix(&script))
        .arg(OTHER)
        .arg(unix(&base))
        .status()
        .unwrap();
    assert!(st.success());
    let (code, out) = cli(&[
        "fmt",
        &base.join("scaffold.toml").to_string_lossy(),
        "--check",
    ]);
    assert_eq!(code, 0, "fmt --check after set-ci-release: {out}");
    let written = std::fs::read_to_string(base.join("scaffold.toml")).unwrap();
    assert!(
        written.contains(&format!("[ci]\nrelease = \"{OTHER}\"\n")),
        "{written}"
    );
    // the table stands exactly where the canonical form has it
    let own = Blueprint::from_toml(&canonical)
        .unwrap()
        .ci
        .unwrap()
        .release;
    assert_eq!(written, canonical.replacen(&own, OTHER, 1));
}

/// bash (Git for Windows) takes forward slashes only.
#[cfg(unix)]
fn unix(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}
