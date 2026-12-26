//! The checks of `announce`: missing, directory, too large, too old, future, the name, and the exact line.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use fs_tool_ci::announce::{line, name_ok, verdict, Refusal};

fn dir() -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("announce");
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn temp(name: &str, bytes: usize) -> PathBuf {
    let p = dir().join(name);
    std::fs::write(&p, vec![b'x'; bytes]).unwrap();
    p
}

const WINDOW: Duration = Duration::from_mins(15);

#[test]
fn a_missing_file_is_refused() {
    let p = dir().join("none.md");
    assert_eq!(
        verdict(&p, 100, WINDOW, SystemTime::now()),
        Err(Refusal::Missing)
    );
}

#[test]
fn a_directory_is_refused() {
    assert_eq!(
        verdict(&dir(), 100, WINDOW, SystemTime::now()),
        Err(Refusal::Missing)
    );
}

#[test]
fn a_file_over_the_limit_is_refused() {
    let p = temp("big.md", 200);
    assert_eq!(
        verdict(&p, 100, WINDOW, SystemTime::now()),
        Err(Refusal::TooLarge(200))
    );
}

#[test]
fn a_file_written_long_ago_is_refused_and_the_edge_passes() {
    let p = temp("old.md", 10);
    let modified = std::fs::metadata(&p).unwrap().modified().unwrap();
    assert_eq!(verdict(&p, 100, WINDOW, modified + WINDOW), Ok(()));
    assert_eq!(
        verdict(&p, 100, WINDOW, modified + WINDOW + Duration::from_secs(1)),
        Err(Refusal::Older)
    );
}

#[test]
fn a_file_dated_in_the_future_is_refused() {
    let p = temp("future.md", 10);
    let modified = std::fs::metadata(&p).unwrap().modified().unwrap();
    assert_eq!(
        verdict(&p, 100, WINDOW, modified - Duration::from_secs(5)),
        Err(Refusal::Future)
    );
}

#[test]
fn a_name_must_be_one_clean_word_line() {
    assert!(name_ok("X1"));
    assert!(!name_ok(""));
    assert!(!name_ok("  "));
    assert!(!name_ok("X1\nready"));
    assert!(!name_ok("X1\u{1b}[0m"));
}

#[test]
fn the_line_is_exact() {
    let p = Path::new("/h/X1.md");
    assert_eq!(
        line("X1", 52, p),
        "X1 at 52 %, handover written /h/X1.md, ready to clear"
    );
}
