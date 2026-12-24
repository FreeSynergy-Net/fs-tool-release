//! Pattern: Arrange-Act-Assert (the wasm32 gate: data rules, the R7 scan, and the command over a scratch checkout with a fake cargo).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use fs_tool_ci::wasm_check::{open_modules, os_hits, Data};

const GOOD: &str = "exception_ceiling = 1\ntokens = [\"libc::\", \"std::process::\", \"/proc\", \"std::fs::\"]\n[[crate]]\nrepo = \"r\"\npackage = \"a\"\nreason = \"x\"\n[[crate]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"x\"\n[[exception]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"y\"\nowner = \"C1\"\nticket = \"t\"\n";

fn toks() -> Vec<String> {
    [
        "libc::",
        "std::process::",
        "/proc",
        "std::fs::",
        "rustix",
        "std::os::",
    ]
    .iter()
    .map(ToString::to_string)
    .collect()
}

#[test]
fn w1_good_data_parses_and_knows_its_exception() {
    let d = Data::parse(GOOD).expect("parse");
    assert!(d.is_exception("r", "b"));
    assert!(!d.is_exception("r", "a"));
}

#[test]
fn w2_data_rules_refuse() {
    let no_owner = GOOD.replace("owner = \"C1\"", "owner = \" \"");
    assert!(Data::parse(&no_owner).is_err());
    let unlisted = GOOD.replace(
        "package = \"b\"\nreason = \"y\"",
        "package = \"zz\"\nreason = \"y\"",
    );
    assert!(Data::parse(&unlisted).is_err());
    let over = GOOD.replace("exception_ceiling = 1", "exception_ceiling = 0");
    assert!(Data::parse(&over).expect_err("ceiling").contains("ceiling"));
    let twice = format!("{GOOD}[[crate]]\nrepo = \"r\"\npackage = \"a\"\nreason = \"x\"\n");
    assert!(Data::parse(&twice).is_err());
}

#[test]
fn w3_the_real_data_file_is_valid() {
    Data::parse(include_str!("../../../data/wasm-crates.toml")).expect("real data");
}

#[test]
fn w4_scan_finds_a_token_and_skips_gated_items_and_comments() {
    let text = "use std::os::unix::io::RawFd;\n// libc::getpid in a comment\n#[cfg(unix)]\nfn f() {\n    let _ = libc::getpid();\n    if x {\n        rustix::foo();\n    }\n}\nfn g() { let _ = std::process::id(); }\n";
    let hits = os_hits(text, &toks());
    let lines: Vec<usize> = hits.iter().map(|h| h.0).collect();
    assert_eq!(lines, vec![1, 10], "{hits:?}");
}

#[test]
fn w5_a_negated_cfg_is_not_a_gate() {
    let hits = os_hits(
        "#[cfg(not(unix))]\nfn f() { let _ = libc::getpid(); }\n",
        &toks(),
    );
    assert_eq!(hits.len(), 1);
}

fn package(root: &Path, name: &str, src: &str) {
    let dir = root.join("crates").join(name);
    fs::create_dir_all(dir.join("src")).expect("dir");
    fs::write(
        dir.join("Cargo.toml"),
        format!("[package]\nname = \"{name}\"\n"),
    )
    .expect("toml");
    fs::write(dir.join("src/lib.rs"), src).expect("lib");
}

fn fake_cargo(root: &Path, fail_for: &str) -> PathBuf {
    let p = root.join("fake-cargo.sh");
    fs::write(&p, format!("#!/bin/sh\necho \"$@\" >> \"{}/calls.txt\"\ncase \"$*\" in *\" {fail_for}\") exit 1;; esac\nexit 0\n", root.display())).expect("script");
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).expect("chmod");
    p
}

fn run(root: &Path, repo: &str, fail_for: &str, data: &str) -> i32 {
    run_full(root, repo, fail_for, data, &[])
}

fn run_with(root: &Path, repo: &str, data: &str, extra: &[&str]) -> i32 {
    run_full(root, repo, "none", data, extra)
}

fn run_full(root: &Path, repo: &str, fail_for: &str, data: &str, extra: &[&str]) -> i32 {
    let data_file = root.join("data.toml");
    fs::write(&data_file, data).expect("data");
    let cargo = fake_cargo(root, fail_for);
    let args: Vec<String> = ["fs-ci", "wasm-check", "--repo", repo, "--dir"]
        .iter()
        .map(ToString::to_string)
        .chain([
            root.display().to_string(),
            "--cargo".into(),
            cargo.display().to_string(),
            "--data".into(),
            data_file.display().to_string(),
        ])
        .chain(extra.iter().map(ToString::to_string))
        .collect();
    fs_tool_ci::cli::main_with(args)
}

#[test]
fn w6_listed_ok_exception_skipped_other_repo_skipped() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "pub fn f() {}\n");
    package(t.path(), "b", "pub fn f() { let _ = libc::getpid(); }\n");
    assert_eq!(
        run(t.path(), "r", "none", GOOD),
        0,
        "b is an exception, a is clean"
    );
    let calls = fs::read_to_string(t.path().join("calls.txt")).expect("calls");
    assert!(calls.contains("check --locked --target wasm32-unknown-unknown -p a"));
    assert!(!calls.contains("-p b"), "an exception is not checked");
    assert_eq!(run(t.path(), "other", "none", GOOD), 0);
}

#[test]
fn w7_a_failing_check_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "pub fn f() {}\n");
    package(t.path(), "b", "");
    assert_eq!(run(t.path(), "r", "a", GOOD), 1);
}

#[test]
fn w8_an_os_token_in_a_listed_package_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(
        t.path(),
        "a",
        "pub fn f() { let _ = std::process::id(); }\n",
    );
    package(t.path(), "b", "");
    assert_eq!(run(t.path(), "r", "none", GOOD), 1);
}

#[test]
fn w9_a_listed_name_that_is_no_package_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "");
    assert_eq!(run(t.path(), "r", "none", GOOD), 1, "b is gone");
}

#[test]
fn w10_bad_data_is_rc_2() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "");
    assert_eq!(
        run(
            t.path(),
            "r",
            "none",
            "exception_ceiling = 0\n[[exception]]\n"
        ),
        2
    );
}

#[test]
fn w11_strings_and_comments_are_no_hits_but_a_url_in_a_string_keeps_the_line() {
    let text =
        "const P: &str = \"/proc/self\";\nconst U: &str = \"https://x\"; let _ = libc::getpid();\n";
    let hits = os_hits(text, &toks());
    assert_eq!(
        hits.iter().map(|h| h.0).collect::<Vec<_>>(),
        vec![2],
        "{hits:?}"
    );
}

#[test]
fn w12_a_gate_is_a_cfg_word_not_a_piece_of_a_string() {
    for open in [
        "#[cfg(feature = \"unix-socket\")]\nfn f() {}\nlet _ = libc::a();\n",
        "#[cfg(any(unix, target_arch = \"wasm32\"))]\nfn f() { let _ = libc::a(); }\n",
        "#[cfg(attestation)]\nfn f() { let _ = libc::a(); }\n",
    ] {
        assert_eq!(os_hits(open, &toks()).len(), 1, "{open}");
    }
    assert_eq!(
        os_hits(
            "#[cfg(all(unix, test))]\nfn f() { let _ = libc::a(); }\n",
            &toks()
        )
        .len(),
        0
    );
    assert_eq!(
        os_hits(
            "#[cfg(feature = \"kit\")]\nfn f() { let _ = libc::a(); }\n",
            &toks()
        )
        .len(),
        0
    );
}

#[test]
fn w13_a_one_line_gated_item_does_not_hide_the_next_line() {
    let hits = os_hits("#[cfg(unix)] use libc::x;\nlet _ = libc::y();\n", &toks());
    assert_eq!(hits.iter().map(|h| h.0).collect::<Vec<_>>(), vec![2]);
    let hits = os_hits("#[cfg(unix)]\nuse libc::x;\nlet _ = libc::y();\n", &toks());
    assert_eq!(hits.iter().map(|h| h.0).collect::<Vec<_>>(), vec![3]);
}

#[test]
fn w14_open_modules_leave_out_gated_declarations() {
    let text = "mod a;\n#[cfg(feature = \"kit\")]\npub mod kit;\n#[cfg(unix)] mod u;\npub mod b;\n";
    assert_eq!(open_modules(text), vec!["a".to_string(), "b".to_string()]);
}

#[test]
fn w15_unknown_keys_and_tables_are_refused() {
    assert!(Data::parse(&GOOD.replace("[[crate]]", "[[crates]]")).is_err());
    assert!(Data::parse(&GOOD.replace("reason = \"y\"", "reason = \"y\"\nextra = 1")).is_err());
    assert!(Data::parse(&GOOD.replace("tokens = [", "tokenz = [")).is_err());
}

#[test]
fn w16_ratchet_against_the_base() {
    let base = Data::parse(GOOD).expect("base");
    let same = Data::parse(GOOD).expect("same");
    assert!(same.ratchet_against(&base).is_ok());
    let raised = Data::parse(&GOOD.replace("exception_ceiling = 1", "exception_ceiling = 3"))
        .expect("raised");
    assert!(raised.ratchet_against(&base).is_err());
    let fewer_tokens = Data::parse(&GOOD.replace("\"/proc\", ", "")).expect("fewer");
    assert!(fewer_tokens.ratchet_against(&base).is_err());
    let no_exception = Data::parse(&GOOD.replace("[[exception]]\nrepo = \"r\"\npackage = \"b\"\nreason = \"y\"\nowner = \"C1\"\nticket = \"t\"\n", "")).expect("none");
    assert!(
        no_exception.ratchet_against(&base).is_ok(),
        "fewer exceptions is allowed"
    );
    assert!(
        base.ratchet_against(&no_exception).is_err(),
        "a new exception is refused"
    );
}

#[test]
fn w17_a_later_green_package_still_says_ok_and_a_gated_module_file_is_not_scanned() {
    let t = tempfile::tempdir().expect("tmp");
    package(
        t.path(),
        "a",
        "mod k;\n#[cfg(feature = \"kit\")]\nmod bad;\n",
    );
    fs::write(
        t.path().join("crates/a/src/bad.rs"),
        "fn f() { let _ = libc::getpid(); }\n",
    )
    .expect("bad");
    fs::write(t.path().join("crates/a/src/k.rs"), "pub fn g() {}\n").expect("k");
    package(t.path(), "b", "");
    let data = GOOD.replace("[[exception]]", "[[ignored]]");
    let _ = data;
    assert_eq!(
        run(t.path(), "r", "none", GOOD),
        0,
        "bad.rs is behind a feature gate, b is an exception"
    );
}

#[test]
fn w18_a_repo_name_that_is_no_repo_is_red() {
    let t = tempfile::tempdir().expect("tmp");
    package(t.path(), "a", "");
    package(t.path(), "b", "");
    let gh = t.path().join("fake-gh.sh");
    fs::write(
        &gh,
        "#!/bin/sh\ncase \"$3\" in */r) exit 0;; *) exit 1;; esac\n",
    )
    .expect("gh");
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("chmod");
    let good = run_with(
        t.path(),
        "r",
        GOOD,
        &["--check-names", "--gh", &gh.display().to_string()],
    );
    assert_eq!(good, 0);
    let bad = GOOD.replace(
        "repo = \"r\"\npackage = \"a\"",
        "repo = \"nope\"\npackage = \"a\"",
    );
    assert_eq!(
        run_with(
            t.path(),
            "r",
            &bad,
            &["--check-names", "--gh", &gh.display().to_string()]
        ),
        1
    );
}
