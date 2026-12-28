//! Pattern: Arrange-Act-Assert (floor 6 and the data lists: a security name gets no row until a pin names its repo, and only that repo may carry
//! it; the list files parse strictly and name `changed_by`).

#![allow(dead_code)]

mod support;

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    generate, parse_accepted_workflows, parse_pinned_owners, parse_skips, parse_transfers,
    sha256_hex, Asset, Attestations, Lists, PinnedOwner, Release, Releases, RepoFacts,
    SecurityNames,
};
use support::{crate_bytes, Folder};

const SIGNER_COMMIT: &str = "5555555555555555555555555555555555555555";
struct World(Vec<Release>);
impl Releases for World {
    fn all(&self) -> Vec<Release> {
        self.0.clone()
    }
}
struct AllValid;
impl Attestations for AllValid {
    fn verified(&self, _: &Release, _: &Asset) -> Result<String, String> {
        Ok(SIGNER_COMMIT.to_string())
    }
}
/// Everything that starts with `fs-secret-` is security-listed, and so is every crate of the repo fs-lib-vault.
struct Secret;
impl SecurityNames for Secret {
    fn lists(&self, name: &str, repo_slug: &str) -> bool {
        name.starts_with("fs-secret-") || repo_slug == "FreeSynergy-Net/fs-lib-vault"
    }
}

fn release(repo: &str, name: &str) -> (World, Folder) {
    let bytes = crate_bytes(name, "0.1.0", "");
    let asset = Asset {
        name: name.into(),
        version: "0.1.0".into(),
        sha256: sha256_hex(&bytes),
        attested_at: 1,
        run_uri: "run/1".into(),
    };
    let facts = RepoFacts {
        slug: repo.into(),
        id: 1,
        fork: false,
        archived: false,
    };
    let world = World(vec![Release {
        repo: facts,
        tag: "v0.1.0".into(),
        tag_commit: "0".repeat(40),
        attested_at: 1,
        assets: vec![asset],
    }]);
    (
        world,
        Folder(BTreeMap::from([(
            (name.to_string(), "0.1.0".to_string()),
            bytes,
        )])),
    )
}

fn red(repo: &str, name: &str, lists: &Lists) -> BTreeMap<String, String> {
    let (world, crates) = release(repo, name);
    generate(&world, &AllValid, &crates, &Secret, lists, &BTreeMap::new()).red
}

#[test]
fn f6a_a_security_name_without_a_pin_gets_no_row() {
    let red = red(
        "FreeSynergy-Net/fs-lib-x",
        "fs-secret-vault",
        &Lists::default(),
    );
    assert!(
        red["FreeSynergy-Net/fs-lib-x"]
            .contains("until data/crate-owners-pinned.toml names its repo"),
        "{red:?}"
    );
}

#[test]
fn f6b_a_security_name_pinned_to_another_repo_gets_no_row_and_the_pinned_repo_gets_one() {
    let lists = Lists {
        pinned: vec![PinnedOwner {
            name: "fs-secret-vault".into(),
            repo: "FreeSynergy-Net/fs-lib-vault".into(),
        }],
        ..Lists::default()
    };
    assert!(
        red("FreeSynergy-Net/fs-lib-x", "fs-secret-vault", &lists)["FreeSynergy-Net/fs-lib-x"]
            .contains("pinned to")
    );
    assert!(red("FreeSynergy-Net/fs-lib-vault", "fs-secret-vault", &lists).is_empty());
}

#[test]
fn f6c_a_name_that_is_not_security_listed_needs_no_pin() {
    assert!(red(
        "FreeSynergy-Net/fs-lib-x",
        "fs-lib-plain",
        &Lists::default()
    )
    .is_empty());
}

#[test]
fn f7_the_assets_of_one_release_must_come_from_one_workflow_run() {
    let (mut world, crates) = release("FreeSynergy-Net/fs-lib-x", "fs-lib-plain");
    let mut second = world.0[0].assets[0].clone();
    second.name = "fs-lib-plain2".into();
    second.run_uri = "run/2".into();
    world.0[0].assets.push(second);
    let report = generate(
        &world,
        &AllValid,
        &crates,
        &Secret,
        &Lists::default(),
        &BTreeMap::new(),
    );
    assert!(
        report.red["FreeSynergy-Net/fs-lib-x"].contains("different workflow runs"),
        "{:?}",
        report.red
    );
    assert!(report.files.is_empty(), "no row from a mixed release");
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn entry(repo: &str, path: &str, tag: &str, sha: &str) -> String {
    format!(
        "[[workflow]]\nrepo = \"{repo}\"\npath = \"{path}\"\ntag = \"{tag}\"\nsha = \"{sha}\"\n"
    )
}

const TOOL: &str = "FreeSynergy-Net/fs-tool-release";
const CI: &str = "FreeSynergy-Net/fs-tool-ci";
const RELEASE: &str = ".github/workflows/release.yml";

fn list(entries: &[String]) -> String {
    format!(
        "changed_by = \"rows of two advisors\"\n{}",
        entries.concat()
    )
}

#[test]
fn l1_accepted_workflows_are_strict() {
    let good = list(&[entry(TOOL, RELEASE, "v0.3.0", SHA)]);
    let accepted = parse_accepted_workflows(&good).expect("good");
    assert_eq!(accepted[0].tag, "v0.3.0");
    assert_eq!(accepted[0].workflow(), format!("{TOOL}/{RELEASE}"));
    assert!(
        parse_accepted_workflows(&entry(TOOL, RELEASE, "v1", SHA)).is_err(),
        "no changed_by"
    );
    assert!(
        parse_accepted_workflows(&list(&[entry(TOOL, RELEASE, "v1", "abc")])).is_err(),
        "short sha"
    );
    assert!(parse_accepted_workflows("not toml [").is_err());
    // An entry without repo or without path is no entry (the signer is a named workflow, not a tag alone).
    let no_repo = format!(
        "changed_by = \"x\"\n[[workflow]]\npath = \"{RELEASE}\"\ntag = \"v1\"\nsha = \"{SHA}\"\n"
    );
    let no_path = format!(
        "changed_by = \"x\"\n[[workflow]]\nrepo = \"{TOOL}\"\ntag = \"v1\"\nsha = \"{SHA}\"\n"
    );
    assert!(parse_accepted_workflows(&no_repo).is_err(), "no repo");
    assert!(parse_accepted_workflows(&no_path).is_err(), "no path");
}

/// The floors in code: the org, the folder and the shape of the names. A row of the data cannot move a signer out of them.
#[test]
fn l1b_the_repo_and_the_path_have_floors_in_code() {
    for (what, repo, path) in [
        ("another org", "evil/fs-tool-ci", RELEASE),
        ("no repo name", "FreeSynergy-Net/", RELEASE),
        ("a nested repo", "FreeSynergy-Net/a/b", RELEASE),
        ("dot dot repo", "FreeSynergy-Net/..", RELEASE),
        ("outside the workflows folder", CI, "scripts/release.yml"),
        ("a sub folder", CI, ".github/workflows/x/release.yml"),
        ("dot dot", CI, ".github/workflows/../release.yml"),
        ("not a workflow file", CI, ".github/workflows/release.sh"),
        ("an empty name", CI, ".github/workflows/.yml"),
    ] {
        let text = list(&[entry(repo, path, "v1", SHA)]);
        assert!(
            parse_accepted_workflows(&text).is_err(),
            "`{what}` was accepted"
        );
    }
    let yaml = list(&[entry(CI, ".github/workflows/release.yaml", "v1", SHA)]);
    assert!(parse_accepted_workflows(&yaml).is_ok(), "the .yaml form");
}

/// A listed signer is the triple (repo, path, sha): the same triple twice is an error; the same sha in another file or repo is another row.
#[test]
fn l1c_the_triple_stands_once() {
    let twice = list(&[
        entry(TOOL, RELEASE, "v0.3.0", SHA),
        entry(TOOL, RELEASE, "v0.4.0", SHA),
    ]);
    assert!(parse_accepted_workflows(&twice).is_err(), "a triple twice");
    let other_path = list(&[
        entry(TOOL, RELEASE, "v0.3.0", SHA),
        entry(TOOL, ".github/workflows/_other.yml", "v0.3.0", SHA),
    ]);
    assert_eq!(
        parse_accepted_workflows(&other_path).expect("rows").len(),
        2
    );
    let other_repo = list(&[
        entry(TOOL, RELEASE, "v0.3.0", SHA),
        entry(CI, RELEASE, "v0.3.0", SHA),
    ]);
    assert_eq!(
        parse_accepted_workflows(&other_repo).expect("rows").len(),
        2
    );
}

#[test]
fn l2_pins_transfers_and_skips_are_strict() {
    let pins = "changed_by = \"x\"\n[[pin]]\nname = \"a\"\nrepo = \"o/r\"\n";
    assert_eq!(parse_pinned_owners(pins).expect("pins").len(), 1);
    assert!(
        parse_pinned_owners(&format!("{pins}[[pin]]\nname = \"a\"\nrepo = \"o/s\"\n")).is_err(),
        "pinned twice"
    );
    assert!(
        parse_pinned_owners("[[pin]]\nname = \"a\"\nrepo = \"o/r\"\n").is_err(),
        "no changed_by"
    );
    let moves = "changed_by = \"x\"\n[[transfer]]\nname = \"a\"\nfrom = \"o/r\"\nto = \"o/s\"\nfrom_version = \"0.2.0\"\n";
    assert_eq!(parse_transfers(moves).expect("transfers")[0].to, "o/s");
    assert!(
        parse_transfers("changed_by = \"x\"\n[[transfer]]\nname = \"a\"\n").is_err(),
        "a missing field"
    );
    let skips = "changed_by = \"x\"\n[[skip]]\nname = \"a\"\nversion = \"1.0.0\"\nreason = \"r\"\n";
    assert_eq!(parse_skips(skips).expect("skips")[0].version, "1.0.0");
}

#[test]
fn f6d_a_crate_with_an_unlisted_name_from_a_listed_repo_needs_a_pin_too() {
    let red = red(
        "FreeSynergy-Net/fs-lib-vault",
        "fs-lib-plain",
        &Lists::default(),
    );
    assert!(
        red["FreeSynergy-Net/fs-lib-vault"]
            .contains("until data/crate-owners-pinned.toml names its repo"),
        "{red:?}"
    );
}
