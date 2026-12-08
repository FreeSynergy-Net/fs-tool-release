//! `fs-release gate . --list-ratchet`: the shipped stock may only shrink, against a file and against `origin/main`, and branch-ci runs it.

mod pcode;

use std::fs;
use std::path::Path;
use std::process::Command;

use pcode::{git, tree};

const STOCK: &str = include_str!("../../../data/gate-stock.toml");
const LIST: &str = "data/gate-stock.toml";

fn gate(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fs-release"))
        .arg("gate")
        .args(args)
        .output()
        .unwrap();
    (
        o.status.code().unwrap(),
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr),
    )
}

/// The ratchet of a checkout holding `new`, against a base list.
fn against(base: &str, new: &str) -> (i32, String) {
    let d = tree(&[(LIST, new), ("base.toml", base)]);
    let at = |p: &str| d.path().join(p).to_string_lossy().into_owned();
    gate(&[&at(""), "--list-ratchet", "--baseline", &at("base.toml")])
}

/// The shipped list with one place more in the first entry that has places.
fn grown() -> String {
    let more = "[[entry.places]]\ncrate = \"fs-new\"\nitem = \"crate\"\n\n[[entry.places]]";
    STOCK.replacen("[[entry.places]]", more, 1)
}

#[test]
fn a_grown_stock_is_red_and_a_shrunk_one_is_not() {
    assert_eq!(against(STOCK, STOCK).0, 0);
    let (rc, out) = against(STOCK, &grown());
    assert_eq!(rc, 1, "{out}");
    assert!(out.contains("place added: fs-new crate"), "{out}");
    let (rc, out) = against(&grown(), STOCK);
    assert_eq!(rc, 0, "{out}");
}

#[test]
fn a_removed_entry_is_red() {
    let (head, rest) = STOCK.split_once("[[entry]]").unwrap();
    let (_, kept) = rest.split_once("[[entry]]").unwrap();
    let (rc, out) = against(STOCK, &format!("{head}[[entry]]{kept}"));
    assert_eq!(rc, 1, "{out}");
    assert!(out.contains("entry removed"), "{out}");
}

#[test]
fn without_a_baseline_the_list_of_origin_main_counts() {
    let d = tree(&[(LIST, STOCK)]);
    let p = d.path().to_string_lossy().into_owned();
    git(d.path(), &["init", "-q", "-b", "work"]);
    let (rc, out) = gate(&[&p, "--list-ratchet"]);
    assert_eq!(rc, 2, "no origin/main is never green: {out}");
    git(d.path(), &["add", "."]);
    git(d.path(), &["commit", "-qm", "list"]);
    git(
        d.path(),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    assert_eq!(gate(&[&p, "--list-ratchet"]).0, 0);
    fs::write(d.path().join(LIST), grown()).unwrap();
    let (rc, out) = gate(&[&p, "--list-ratchet"]);
    assert_eq!(rc, 1, "{out}");
}

#[test]
fn the_step_is_in_the_branch_ci_and_its_result_is_collected() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/branch-ci.yml");
    let t = fs::read_to_string(p).unwrap();
    assert!(t.contains("-p fs-release -- gate . --list-ratchet\n"));
    assert!(t.contains("gate-ratchet ${{ steps.gate-ratchet.outcome }}"));
}
