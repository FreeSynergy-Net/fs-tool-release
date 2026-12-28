//! Pattern: Arrange-Act-Assert (kit rows K1-K3 of the R2 plan on real `.crate` archives: regeneration gives the same bytes; a changed checksum
//! is red; a second repo for a name is red and a transfer line moves it).

#![allow(dead_code)]

mod support;

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    generate, path_of, Asset, Attestations, CrateFiles, Lists, Release, Releases, RepoFacts, Row,
    Transfer,
};
use support::{crate_bytes, Folder};

/// No name is security-listed in these rows (the floor has its own rows in tests/floors.rs).
struct NoSecurity;
impl fs_tool_index_generator::SecurityNames for NoSecurity {
    fn lists(&self, _: &str, _: &str) -> bool {
        false
    }
}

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

fn repo(slug: &str, id: u64) -> RepoFacts {
    RepoFacts {
        slug: slug.into(),
        id,
        fork: false,
        archived: false,
    }
}

/// A release of `name vers` whose asset digest is the real sha256 of the archive; the archive goes into `crates`.
fn release(crates: &mut Folder, repo: RepoFacts, at: u64, name: &str, vers: &str) -> Release {
    let bytes = crate_bytes(name, vers, "");
    let sha256 = fs_tool_index_generator::sha256_hex(&bytes);
    crates.0.insert((name.to_string(), vers.to_string()), bytes);
    Release {
        repo,
        tag: format!("v{vers}"),
        tag_commit: "0".repeat(40),
        attested_at: at,
        assets: vec![Asset {
            name: name.into(),
            version: vers.into(),
            sha256,
            attested_at: at,
            run_uri: "run/1".into(),
        }],
    }
}

fn files(
    world: &World,
    crates: &dyn CrateFiles,
    previous: &BTreeMap<(String, String), Row>,
) -> BTreeMap<String, String> {
    generate(
        world,
        &AllValid,
        crates,
        &NoSecurity,
        &Lists::default(),
        previous,
    )
    .files
}

#[test]
fn k1_the_same_releases_twice_and_in_another_order_give_the_same_bytes() {
    let mut crates = Folder(BTreeMap::new());
    let a = release(
        &mut crates,
        repo("FreeSynergy-Net/fs-lib-a", 1),
        10,
        "fs-lib-a",
        "0.1.0",
    );
    let b = release(
        &mut crates,
        repo("FreeSynergy-Net/fs-lib-b", 2),
        20,
        "fs-lib-b",
        "0.2.0",
    );
    let one = files(
        &World(vec![a.clone(), b.clone()]),
        &crates,
        &BTreeMap::new(),
    );
    assert!(one.contains_key(&path_of("fs-lib-a")), "{one:?}");
    assert_eq!(
        one,
        files(
            &World(vec![a.clone(), b.clone()]),
            &crates,
            &BTreeMap::new()
        )
    );
    assert_eq!(one, files(&World(vec![b, a]), &crates, &BTreeMap::new()));
}

#[test]
fn k2_a_row_that_exists_with_another_checksum_is_red_and_the_repo_is_named() {
    let mut crates = Folder(BTreeMap::new());
    let r = release(
        &mut crates,
        repo("FreeSynergy-Net/fs-lib-a", 1),
        10,
        "fs-lib-a",
        "0.1.0",
    );
    let mut previous = BTreeMap::new();
    previous.insert(
        ("fs-lib-a".to_string(), "0.1.0".to_string()),
        Row::new("fs-lib-a", "0.1.0", "OTHER"),
    );
    let report = generate(
        &World(vec![r]),
        &AllValid,
        &crates,
        &NoSecurity,
        &Lists::default(),
        &previous,
    );
    assert!(
        report.red.contains_key("FreeSynergy-Net/fs-lib-a"),
        "{:?}",
        report.red
    );
}

#[test]
fn k3_a_second_repo_for_a_name_is_red_and_a_transfer_line_moves_the_name() {
    let mut crates = Folder(BTreeMap::new());
    let first = release(
        &mut crates,
        repo("FreeSynergy-Net/fs-lib-a", 1),
        10,
        "fs-shared",
        "0.1.0",
    );
    let second = release(
        &mut crates,
        repo("FreeSynergy-Net/fs-lib-b", 2),
        20,
        "fs-shared",
        "0.2.0",
    );
    let world = World(vec![first, second]);
    let report = generate(
        &world,
        &AllValid,
        &crates,
        &NoSecurity,
        &Lists::default(),
        &BTreeMap::new(),
    );
    assert!(
        report.red.contains_key("FreeSynergy-Net/fs-lib-b"),
        "{:?}",
        report.red
    );
    assert!(!report.red.contains_key("FreeSynergy-Net/fs-lib-a"));
    assert!(report.files[&path_of("fs-shared")].contains("0.1.0"));
    assert!(!report.files[&path_of("fs-shared")].contains("0.2.0"));
    let lists = Lists {
        transfers: vec![Transfer {
            name: "fs-shared".into(),
            from: "FreeSynergy-Net/fs-lib-a".into(),
            to: "FreeSynergy-Net/fs-lib-b".into(),
            from_version: "0.2.0".into(),
        }],
        ..Lists::default()
    };
    let moved = generate(
        &world,
        &AllValid,
        &crates,
        &NoSecurity,
        &lists,
        &BTreeMap::new(),
    );
    assert!(moved.red.is_empty(), "{:?}", moved.red);
    assert!(moved.files[&path_of("fs-shared")].contains("0.2.0"));
}
