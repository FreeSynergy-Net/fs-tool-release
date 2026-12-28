//! Pattern: none (test). `fs-release index compare` over two folders and the refusals of `fs-release index generate` before any work.

use std::path::{Path, PathBuf};

use fs_release::cli::main_with;

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

const ROW_A: &str = "{\"name\":\"fs-lib-a\",\"vers\":\"0.1.0\",\"deps\":[],\"cksum\":\"aa\",\"features\":{},\"yanked\":false}\n";
const ROW_B: &str = "{\"name\":\"fs-lib-a\",\"vers\":\"0.1.0\",\"deps\":[],\"cksum\":\"bb\",\"features\":{},\"yanked\":false}\n";

fn put(dir: &Path, path: &str, text: &str) {
    let file = dir.join(path);
    std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    std::fs::write(file, text).expect("write");
}

fn run(args: &[&str]) -> i32 {
    let mut all = vec!["fs-release".to_string(), "index".to_string()];
    all.extend(args.iter().map(|a| (*a).to_string()));
    main_with(all)
}

#[test]
fn i1_two_equal_folders_compare_equal() {
    let (a, b) = (folder("index-i1-a"), folder("index-i1-b"));
    put(&a, "fs/-l/fs-lib-a", ROW_A);
    put(&b, "fs/-l/fs-lib-a", ROW_A);
    assert_eq!(
        run(&["compare", a.to_str().unwrap(), b.to_str().unwrap()]),
        0
    );
}

#[test]
fn i2_a_differing_checksum_is_rc_1() {
    let (a, b) = (folder("index-i2-a"), folder("index-i2-b"));
    put(&a, "fs/-l/fs-lib-a", ROW_A);
    put(&b, "fs/-l/fs-lib-a", ROW_B);
    assert_eq!(
        run(&["compare", a.to_str().unwrap(), b.to_str().unwrap()]),
        1
    );
}

#[test]
fn i3_empty_folders_are_never_an_equality_proof() {
    let (a, b) = (folder("index-i3-a"), folder("index-i3-b"));
    assert_eq!(
        run(&["compare", a.to_str().unwrap(), b.to_str().unwrap()]),
        1
    );
}

#[test]
fn i4_generate_refuses_an_output_folder_that_is_not_empty_before_any_work() {
    let out = folder("index-i4-out");
    put(&out, "old-file", "x");
    let other = folder("index-i4-other");
    let rc = run(&[
        "generate",
        "--tool-checkout",
        other.to_str().unwrap(),
        "--old-index",
        other.to_str().unwrap(),
        "--scratch",
        other.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(rc, 1);
    assert_eq!(std::fs::read_to_string(out.join("old-file")).unwrap(), "x");
}

#[test]
fn i5_the_summary_line_is_one_key_value_line_that_starts_with_result() {
    let (a, b) = (folder("index-i5-a"), folder("index-i5-b"));
    put(&a, "fs/-l/fs-lib-a", ROW_A);
    put(&b, "fs/-l/fs-lib-a", ROW_A);
    let same = fs_release::index_cmd::compare_dirs(&a, &b, None, None).unwrap();
    let line = same.line("abc");
    assert!(
        line.starts_with("result=equal rows=1 reference_rows=1 different=0"),
        "{line}"
    );
    assert!(line.ends_with("reference_commit=abc") && !line.contains('\n'));
    put(&b, "fs/-l/fs-lib-a", ROW_B);
    let other = fs_release::index_cmd::compare_dirs(&a, &b, None, None).unwrap();
    assert!(other.line("abc").starts_with("result=different rows=1"));
}

#[test]
fn i6_could_not_ask_has_its_own_exit_code() {
    use fs_release::index_cmd::{exit_code, COULD_NOT_ASK};
    use fs_tool_index_github::RunError;
    assert_eq!(COULD_NOT_ASK, 3);
    assert_eq!(exit_code(&RunError::CouldNotAsk("rate limit".into())), 3);
    assert_eq!(exit_code(&RunError::Red("a changed row".into())), 1);
}

const SUM_C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
const COMMIT: &str = "247e9faca167d775a5b89721ee59d65df30e61aa";
const FREEZE: &str = "4c7064c6619ec8ab0ed665ec77277f9ed8130dc9";
const TAG_SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn row_c(cksum: &str) -> String {
    format!("{{\"name\":\"fs-lib-c\",\"vers\":\"0.3.0\",\"deps\":[],\"cksum\":\"{cksum}\",\"features\":{{}},\"yanked\":false}}\n")
}

fn additions_file(name: &str, cksum: &str) -> PathBuf {
    let file = folder(name).join("expected-additions.toml");
    let text = format!(
        "# source: fs-crates commit {COMMIT}\n# freeze: fs-crates commit {FREEZE}\n\n[[addition]]\ncksum = \"{cksum}\"\ncrate = \"fs-lib-c\"\nkind = \"attested\"\nrepo = \"FreeSynergy-Net/fs-lib-c\"\nsha = \"{TAG_SHA}\"\ntag = \"v0.3.0\"\nversion = \"0.3.0\"\n"
    );
    std::fs::write(&file, text).expect("write");
    file
}

/// I-8: `index compare --additions`: a generated-only row is equal only when the file lists it with the same checksum.
#[test]
fn i8_compare_with_additions_accepts_only_the_listed_extra_row() {
    let (a, b) = (folder("index-i8-a"), folder("index-i8-b"));
    put(&a, "fs/-l/fs-lib-a", ROW_A);
    put(&a, "fs/-l/fs-lib-c", &row_c(SUM_C));
    put(&b, "fs/-l/fs-lib-a", ROW_A);
    let none = fs_release::index_cmd::compare_dirs(&a, &b, None, None).unwrap();
    assert!(!none.equal, "no list: a generated-only row is a difference");
    let listed =
        fs_release::index_cmd::compare_dirs(&a, &b, Some(&additions_file("i8-ok", SUM_C)), None)
            .unwrap();
    assert!(listed.equal, "{}", listed.text);
    assert_eq!(listed.expected, 1);
    assert!(listed.line("abc").contains("expected=1"));
    let other = "d".repeat(64);
    let wrong =
        fs_release::index_cmd::compare_dirs(&a, &b, Some(&additions_file("i8-bad", &other)), None)
            .unwrap();
    assert!(!wrong.equal, "another checksum is not accepted");
    let missing = folder("i8-none").join("nope.toml");
    assert!(fs_release::index_cmd::compare_dirs(&a, &b, Some(&missing), None).is_err());
}
