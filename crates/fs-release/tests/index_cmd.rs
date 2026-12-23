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
    let same = fs_release::index_cmd::compare_dirs(&a, &b).unwrap();
    let line = same.line("abc");
    assert!(
        line.starts_with("result=equal rows=1 reference_rows=1 different=0"),
        "{line}"
    );
    assert!(line.ends_with("reference_commit=abc") && !line.contains('\n'));
    put(&b, "fs/-l/fs-lib-a", ROW_B);
    let other = fs_release::index_cmd::compare_dirs(&a, &b).unwrap();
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
