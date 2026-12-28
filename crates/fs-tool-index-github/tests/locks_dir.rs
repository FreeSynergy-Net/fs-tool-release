//! Pattern: Arrange-Act-Assert (the folder of locks: strict, because a lock skipped silently would only make the pruning bigger).

use std::path::PathBuf;

use fs_tool_index_github::read_locks_dir;

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("locks-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dir");
    d
}

const LOCK: &str = "version = 3\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n";

#[test]
fn l1_every_lock_file_of_the_folder_is_read_and_the_names_are_a_union() {
    let d = dir("l1");
    std::fs::write(d.join("fs-one.lock"), LOCK).unwrap();
    std::fs::write(d.join("fs-two.lock"), LOCK.replace("1.0.0", "1.1.0")).unwrap();
    assert_eq!(read_locks_dir(&d).expect("read").len(), 2);
}

#[test]
fn l2_an_empty_folder_reads_as_an_empty_set_for_the_caller_to_refuse() {
    assert_eq!(
        read_locks_dir(&dir("l2")).expect("read"),
        fs_tool_index_generator::Locked::default()
    );
}

#[test]
fn l3_a_file_with_another_name_a_sub_folder_and_a_broken_lock_are_errors() {
    for (name, make) in [
        ("l3a", "notes.txt"),
        ("l3b", "broken.lock"),
        ("l3c", "sub.lock"),
    ] {
        let d = dir(name);
        match make {
            "notes.txt" => std::fs::write(d.join(make), LOCK).unwrap(),
            "broken.lock" => std::fs::write(d.join(make), "not = [ toml").unwrap(),
            _ => std::fs::create_dir(d.join(make)).unwrap(),
        }
        assert!(read_locks_dir(&d).is_err(), "{make}");
    }
}

#[test]
fn l4_a_symlink_named_like_a_lock_is_an_error() {
    let d = dir("l4");
    std::fs::write(d.join("real.lock"), LOCK).unwrap();
    std::os::unix::fs::symlink(d.join("real.lock"), d.join("link.lock")).unwrap();
    assert!(read_locks_dir(&d).is_err());
}

#[test]
fn l5_a_missing_folder_is_an_error() {
    assert!(read_locks_dir(&dir("l5").join("nothing")).is_err());
}

#[test]
fn l6_a_file_that_is_only_dot_lock_or_ends_in_upper_case_lock_is_an_error() {
    for name in [".lock", "fs-x.LOCK"] {
        let d = dir("l6");
        std::fs::write(d.join(name), LOCK).unwrap();
        assert!(read_locks_dir(&d).is_err(), "{name}");
    }
}
