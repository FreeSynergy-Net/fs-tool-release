//! Pattern: none (test). The old stock of the gate `frozen-dependency`: a finding of the stock is old (no failure), one outside it is new (red), a place no
//! longer found is gone, a repo without an entry has no stock, and `--stock-out` text is read back by the same reader.

use fs_release_chain::frozen_dependency::{check_hits, Hit};
use fs_release_chain::frozen_repos::FrozenRepos;
use fs_release_chain::frozen_stock::{entry_text, old_places, sort};
use std::fs;
use std::path::Path;

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn frozen() -> FrozenRepos {
    FrozenRepos::parse(
        "[[repo]]\nname = \"fs-module-movie\"\nclass = \"sheet\"\nsince = \"2026-12-23\"\n\n[[repo]]\nname = \"fs-kernel-types\"\nclass = \"kernel\"\nsince = \"2026-12-23\"\n",
    )
    .unwrap()
}

const MANIFEST: &str =
    "[package]\nname = \"fs-x\"\nversion = \"0.1.0\"\n\n[dependencies]\nfs-conformance = \"0.1\"\n";
const LOCK: &str = "[[package]]\nname = \"fs-conformance\"\nversion = \"0.1.0\"\nsource = \"registry+https://github.com/FreeSynergy-Net/fs-crates\"\n";

fn hits() -> Vec<Hit> {
    let t = tempfile::tempdir().unwrap();
    put(&t.path().join("Cargo.toml"), MANIFEST);
    put(&t.path().join("Cargo.lock"), LOCK);
    check_hits(t.path(), &frozen(), None).unwrap()
}

fn stock(places: &str) -> String {
    format!("[[entry]]\nrepo = \"FreeSynergy-Net/fs-x\"\nrepository_id = 77\ncheck = \"frozen-dependency\"\n{places}\n[[entry]]\nrepo = \"FreeSynergy-Net/fs-y\"\nrepository_id = 78\ncheck = \"extends\"\nplaces = []\n")
}

const PLACE: &str = "\n[[entry.places]]\ncrate = \"fs-kernel-types\"\nitem = \"fs-conformance\"\n";

#[test]
fn manifest_and_lock_of_one_crate_are_one_place() {
    let found = hits();
    assert_eq!(found.len(), 2, "{found:?}");
    let places: std::collections::BTreeSet<_> =
        found.iter().filter_map(|h| h.place.clone()).collect();
    assert_eq!(places.len(), 1, "{places:?}");
}

#[test]
fn a_finding_of_the_stock_is_old_and_one_outside_is_new() {
    let taken = old_places(&stock(PLACE), "fs-x", None).unwrap().unwrap();
    let s = sort(hits(), Some(&taken));
    assert_eq!((s.new.len(), s.gone.len()), (0, 0), "{s:?}");
    assert_eq!(s.old.len(), 2);
    let empty = old_places(&stock("places = []\n"), "fs-x", None)
        .unwrap()
        .unwrap();
    let s = sort(hits(), Some(&empty));
    assert_eq!(s.new.len(), 2, "{s:?}");
}

#[test]
fn a_place_no_longer_found_is_gone() {
    let two =
        format!("{PLACE}\n[[entry.places]]\ncrate = \"fs-kernel-types\"\nitem = \"fs-other\"\n");
    let taken = old_places(&stock(&two), "fs-x", None).unwrap().unwrap();
    let s = sort(hits(), Some(&taken));
    assert_eq!(
        s.gone,
        vec![("fs-kernel-types".to_owned(), "fs-other".to_owned())]
    );
}

#[test]
fn no_entry_means_no_stock_and_everything_is_new() {
    assert!(old_places(&stock(PLACE), "fs-z", None).unwrap().is_none());
    let s = sort(hits(), None);
    assert_eq!(s.new.len(), 2);
    // the other check of the same repo is not this stock
    assert!(old_places(&stock(PLACE), "fs-y", None).unwrap().is_none());
}

#[test]
fn the_row_is_found_by_the_repository_id_when_given() {
    assert!(old_places(&stock(PLACE), "renamed-repo", Some(77))
        .unwrap()
        .is_some());
    assert!(old_places(&stock(PLACE), "fs-x", Some(99))
        .unwrap()
        .is_none());
}

#[test]
fn a_finding_without_a_place_is_never_old() {
    let lone = vec![Hit {
        line: "Cargo.lock is missing".to_owned(),
        place: None,
    }];
    let taken = old_places(&stock(PLACE), "fs-x", None).unwrap().unwrap();
    assert_eq!(sort(lone, Some(&taken)).new.len(), 1);
}

#[test]
fn the_entry_written_by_the_tool_is_read_back() {
    let text = entry_text("FreeSynergy-Net/fs-x", 77, &hits());
    let taken = old_places(&text, "fs-x", Some(77)).unwrap().unwrap();
    assert_eq!(taken.len(), 1, "{text}");
    assert_eq!(sort(hits(), Some(&taken)).new.len(), 0);
}

#[test]
fn a_list_that_does_not_parse_is_an_error() {
    assert!(old_places("[[entry]\n", "fs-x", None).is_err());
}
