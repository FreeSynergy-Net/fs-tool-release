//! Pattern: Arrange-Act-Assert (the fetcher of the live locks over a FAKE `gh`: every tracked lock, all or nothing, fail closed).

mod support_releases;

use fs_tool_index_github::{fetch_locks, read_locks_dir, write_locks, CollectError};
use serde_json::{json, Value};
use support_releases::*;

const LOCK: &str = "version = 3\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n";
const LOCK2: &str = "version = 3\n\n[[package]]\nname = \"b\"\nversion = \"2.0.0\"\n";

fn repo_of(name: &str, archived: bool) -> Value {
    json!({"full_name": format!("FreeSynergy-Net/{name}"), "id": 1, "fork": false, "archived": archived, "default_branch": "main"})
}

fn blob_sha(n: u8) -> String {
    format!("{n:040x}")
}

fn entry(path: &str, mode: &str, kind: &str, sha: &str) -> Value {
    json!({"path": path, "mode": mode, "type": kind, "sha": sha})
}

/// The tree of `name` on main with these entries; the blobs are put by the caller.
fn tree(fake: &Fake, name: &str, entries: &[Value], truncated: bool) {
    fake.put_json(
        &format!("repos/FreeSynergy-Net/{name}/git/trees/main?recursive=1"),
        &json!({"sha": "0".repeat(40), "tree": entries, "truncated": truncated}),
    );
}

fn blob(fake: &Fake, name: &str, n: u8, text: &str) {
    fake.put(
        &format!("repos/FreeSynergy-Net/{name}/git/blobs/{}", blob_sha(n)),
        text,
    );
}

#[test]
fn f1_every_live_repo_with_a_lock_gets_its_files_a_repo_without_gets_none_archived_is_left_out() {
    let _serial = serial();
    let fake = Fake::new("fetch-f1");
    fake.org(&json!([
        repo_of("fs-a", false),
        repo_of("fs-b", false),
        repo_of("fs-old", true)
    ]));
    tree(
        &fake,
        "fs-a",
        &[
            entry("Cargo.lock", "100644", "blob", &blob_sha(1)),
            entry("src/lib.rs", "100644", "blob", &blob_sha(9)),
            entry("sub/dir/Cargo.lock", "100644", "blob", &blob_sha(2)),
        ],
        false,
    );
    blob(&fake, "fs-a", 1, LOCK);
    blob(&fake, "fs-a", 2, LOCK2);
    tree(
        &fake,
        "fs-b",
        &[entry("README.md", "100644", "blob", &blob_sha(3))],
        false,
    );
    let got = fetch_locks(&fake.gh()).expect("fetch");
    assert_eq!(
        got.files.keys().collect::<Vec<_>>(),
        ["fs-a@sub@dir.lock", "fs-a.lock"]
    );
    assert_eq!(got.files["fs-a.lock"], LOCK, "byte for byte");
    assert_eq!(got.files["fs-a@sub@dir.lock"], LOCK2);
    assert_eq!(got.no_lock, ["fs-b"]);
    let out = fake.dir.join("locks-out");
    write_locks(&out, &got).expect("write");
    assert_eq!(read_locks_dir(&out).expect("read").len(), 2);
}

#[test]
fn f2_any_failed_call_that_is_not_a_missing_tree_fails_the_whole_fetch() {
    let _serial = serial();
    let fake = Fake::new("fetch-f2");
    fake.org(&json!([repo_of("fs-a", false), repo_of("fs-b", false)]));
    tree(
        &fake,
        "fs-a",
        &[entry("Cargo.lock", "100644", "blob", &blob_sha(1))],
        false,
    );
    blob(&fake, "fs-a", 1, LOCK);
    // fs-b has no tree fixture: the fake exits 1 with another message (a rate limit or a network error looks the same)
    let got = fetch_locks(&fake.gh());
    assert!(matches!(got, Err(CollectError::CouldNotAsk(_))), "{got:?}");
    // a repo with no tree at all (404) is a repo without a lock
    fake.put_404("repos/FreeSynergy-Net/fs-b/git/trees/main?recursive=1");
    assert_eq!(fetch_locks(&fake.gh()).expect("fetch").no_lock, ["fs-b"]);
}

#[test]
fn f3_a_truncated_tree_a_symlinked_lock_a_broken_lock_and_a_wild_name_are_red() {
    let _serial = serial();
    let red = |fake: &Fake| matches!(fetch_locks(&fake.gh()), Err(CollectError::Red(_)));
    let fake = Fake::new("fetch-f3-empty");
    fake.org(&json!([]));
    assert!(red(&fake), "an empty listing");
    let fake = Fake::new("fetch-f3-none");
    fake.org(&json!([repo_of("fs-a", false)]));
    tree(&fake, "fs-a", &[], false);
    assert!(red(&fake), "no lock at all");
    let fake = Fake::new("fetch-f3-trunc");
    fake.org(&json!([repo_of("fs-a", false)]));
    tree(
        &fake,
        "fs-a",
        &[entry("Cargo.lock", "100644", "blob", &blob_sha(1))],
        true,
    );
    blob(&fake, "fs-a", 1, LOCK);
    assert!(red(&fake), "a truncated tree could hide a lock");
    let fake = Fake::new("fetch-f3-link");
    fake.org(&json!([repo_of("fs-a", false)]));
    tree(
        &fake,
        "fs-a",
        &[entry("Cargo.lock", "120000", "blob", &blob_sha(1))],
        false,
    );
    blob(&fake, "fs-a", 1, "real.lock");
    assert!(red(&fake), "a symlinked lock");
    let fake = Fake::new("fetch-f3-broken");
    fake.org(&json!([repo_of("fs-a", false)]));
    tree(
        &fake,
        "fs-a",
        &[entry("Cargo.lock", "100644", "blob", &blob_sha(1))],
        false,
    );
    blob(&fake, "fs-a", 1, "this is = not [ a lock");
    assert!(red(&fake), "a file that is no lock");
    let fake = Fake::new("fetch-f3-branch");
    let mut wild = repo_of("fs-a", false);
    wild["default_branch"] = json!("main&per_page=1");
    fake.org(&json!([wild]));
    assert!(red(&fake), "a branch name that is not plain");
    let fake = Fake::new("fetch-f3-path");
    fake.org(&json!([repo_of("fs-a", false)]));
    tree(
        &fake,
        "fs-a",
        &[
            entry("Cargo.lock", "100644", "blob", &blob_sha(1)),
            entry("we ird/Cargo.lock", "100644", "blob", &blob_sha(2)),
        ],
        false,
    );
    blob(&fake, "fs-a", 1, LOCK);
    blob(&fake, "fs-a", 2, LOCK);
    assert!(red(&fake), "a lock path with another character");
}

#[test]
fn f4_the_output_folder_must_be_empty_or_missing_and_a_failed_write_leaves_nothing() {
    let _serial = serial();
    let fake = Fake::new("fetch-f4");
    fake.org(&json!([repo_of("fs-a", false)]));
    tree(
        &fake,
        "fs-a",
        &[entry("Cargo.lock", "100644", "blob", &blob_sha(1))],
        false,
    );
    blob(&fake, "fs-a", 1, LOCK);
    let got = fetch_locks(&fake.gh()).expect("fetch");
    let full = fake.dir.join("locks-full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("note.txt"), "x").unwrap();
    assert!(write_locks(&full, &got).is_err());
    assert!(!full.join("fs-a.lock").exists());
    let empty = fake.dir.join("locks-empty");
    std::fs::create_dir_all(&empty).unwrap();
    write_locks(&empty, &got).expect("an empty folder is fine");
    assert!(empty.join("fs-a.lock").is_file());
}
