//! Pattern: Arrange-Act-Assert (the profile `signing` through the Audit with a stock, the way the job `verifier-mint` runs it: stock taken clean = green, stock not taken = red, a mint = red).

mod support;

use fs_gate::audit::{Audit, Judged};
use fs_gate::names::ProfileName;
use fs_gate::profile::{self, Profiles};
use fs_gate::stock::Stock;
use support::*;

/// The check under the profile `name` of the SHIPPED `data/gate-profiles.toml` (not the test profiles of `support`).
fn judge(repo: &fs_gate::subject::Repo, profile_name: &str, stock: &Stock) -> Judged {
    judge_with_report(repo, profile_name, stock).0
}

fn judge_with_report(
    repo: &fs_gate::subject::Repo,
    profile_name: &str,
    stock: &Stock,
) -> (Judged, fs_gate::report::Report) {
    let all = Profiles::parse(profile::EMBEDDED, &ids()).unwrap();
    let profile = all
        .named(&ProfileName(profile_name.into()))
        .unwrap()
        .clone();
    let audit = Audit::new(repo, &profile, stock);
    let judged = audit.run(check("sealed-constructor").as_ref());
    (judged, audit.into_report())
}

const MINT: &str = "pub fn m(v: &dyn Verifier) { let _ = Verified::by(v, 1, 2); }\n";
const CLEAN: &str = "pub fn read(proof: Verified) -> usize { proof.len() }\n";

fn consumer(file: &str) -> fs_gate::subject::Repo {
    let dir = checkout(&[
        ("Cargo.toml", "[package]\nname = \"fs-module-x\"\n"),
        ("src/lib.rs", "//! x\n"),
        ("src/a.rs", file),
    ]);
    read(&dir, 77)
}

fn stock_of(repo_id: u64, places: &str) -> Stock {
    let text = format!(
        "[[entry]]\nrepo = \"o/x\"\nrepository_id = {repo_id}\ncheck = \"sealed-constructor\"\nplaces = {places}\n"
    );
    Stock::parse(&text, &ids()).unwrap()
}

#[test]
fn a_clean_repo_with_its_stock_taken_is_green_in_the_signing_profile() {
    let repo = consumer(CLEAN);
    let judged = judge(&repo, "signing", &stock_of(77, "[]"));
    assert_eq!(judged, Judged::Clean);
}

#[test]
fn a_repo_without_its_stock_is_red_even_when_it_is_clean_and_the_text_says_so() {
    let repo = consumer(CLEAN);
    let judged = judge(&repo, "signing", &Stock::default());
    assert!(
        matches!(&judged, Judged::Red(t) if t.contains("stock not taken")),
        "{judged:?}"
    );
    // another repository's entry does not count
    let other = judge(&repo, "signing", &stock_of(78, "[]"));
    assert!(
        matches!(&other, Judged::Red(t) if t.contains("stock not taken")),
        "{other:?}"
    );
}

#[test]
fn a_mint_outside_the_family_is_red_in_a_repo_whose_stock_is_taken_clean() {
    let repo = consumer(MINT);
    let judged = judge(&repo, "signing", &stock_of(77, "[]"));
    assert!(
        matches!(&judged, Judged::Red(t) if t.contains("Verified") && t.contains("fs-module-x")),
        "{judged:?}"
    );
}

#[test]
fn the_report_profile_does_not_block_the_same_mint() {
    let repo = consumer(MINT);
    let judged = judge(&repo, "report", &stock_of(77, "[]"));
    assert!(matches!(judged, Judged::Noted(n) if n > 0), "{judged:?}");
}

#[test]
fn the_shipped_stock_has_a_sealed_constructor_entry_for_every_signing_repo() {
    // the repositories that reached fs-kernel-signing when the job was added (their ids are the GitHub repository ids): the stock is taken before the job runs there
    let stock = include_str!("../../../data/gate-stock.toml");
    for (name, id) in [
        ("fs-catalog-appstream", 1_486_418_579_u64),
        ("fs-kernel-components", 1_448_410_428_u64),
        ("fs-kernel-forms", 1_448_472_198_u64),
        ("fs-kernel-interfaces", 1_448_145_083_u64),
        ("fs-kernel-object-host", 1_504_933_228_u64),
        ("fs-kernel-rpc", 1_460_425_160_u64),
        ("fs-kernel-starter", 1_464_401_927_u64),
        ("fs-lib-package-command", 1_486_900_610_u64),
        ("fs-module-capture", 1_486_426_609_u64),
        ("fs-module-catalog", 1_486_416_473_u64),
        ("fs-module-group", 1_479_748_935_u64),
        ("fs-module-packages", 1_486_416_534_u64),
        ("fs-module-person", 1_470_086_638_u64),
        ("fs-module-settings", 1_486_974_443_u64),
        ("fs-module-workflow", 1_496_604_261_u64),
        ("fs-os-deb", 1_486_416_705_u64),
        ("fs-os-root", 1_507_510_961_u64),
        ("fs-os-rpm", 1_486_416_654_u64),
        ("fs-os-targz", 1_486_416_598_u64),
        ("fs-signing-openpgp", 1_486_454_134_u64),
    ] {
        let entry = format!("repo = \"FreeSynergy-Net/{name}\"\nrepository_id = {id}\ncheck = \"sealed-constructor\"\n");
        assert!(
            stock.contains(&entry),
            "no sealed-constructor stock for {name}"
        );
    }
}

/// The stock a first run takes of `repo` (what `fs-ci gate --stock-out` writes).
fn taken_of(repo: &fs_gate::subject::Repo) -> Stock {
    let (_, report) = judge_with_report(repo, "signing", &Stock::default());
    Stock::of(report.stock_entries(repo))
}

const TWO_FNS: &str =
    "pub fn a(v: &dyn Verifier) { let _ = Verified::by(v, 1, 2); }\npub fn b() {}\n";

#[test]
fn a_stocked_mint_that_moves_down_a_line_stays_old_and_a_mint_in_another_fn_is_new() {
    let stock = taken_of(&consumer(TWO_FNS));
    // the same mint, three lines further down, the file otherwise unchanged
    let moved = format!("// a\n// b\n// c\n{TWO_FNS}");
    assert_eq!(judge(&consumer(&moved), "signing", &stock), Judged::Clean);
    // a second mint in ANOTHER fn of the stocked file is new
    let more = "pub fn a(v: &dyn Verifier) { let _ = Verified::by(v, 1, 2); }\npub fn b(v: &dyn Verifier) { let _ = Verified::by(v, 3, 4); }\n";
    let judged = judge(&consumer(more), "signing", &stock);
    assert!(
        matches!(&judged, Judged::Red(t) if t.contains("fn b")),
        "{judged:?}"
    );
    // a second mint in the SAME fn is the second of that place: new as well
    let twice = "pub fn a(v: &dyn Verifier) { let _ = Verified::by(v, 1, 2); let _ = Verified::by(v, 5, 6); }\npub fn b() {}\n";
    let judged = judge(&consumer(twice), "signing", &stock);
    assert!(
        matches!(&judged, Judged::Red(t) if t.contains("#2")),
        "{judged:?}"
    );
    // the line is in the report for the reader, not in the key of the stock
    let (_, report) = judge_with_report(&consumer(TWO_FNS), "signing", &Stock::default());
    let text = report.to_string();
    assert!(
        text.contains("src/a.rs") && !stock_text(&stock).contains("src/a.rs:1"),
        "{text}"
    );
}

fn stock_text(stock: &Stock) -> String {
    stock.text().unwrap()
}
