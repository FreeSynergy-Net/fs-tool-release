//! Pattern: Arrange-Act-Assert (kit rows K1-K3 of the R2 plan, RED first: regeneration gives the same bytes; a changed checksum is red; a second repo for a name is red and a transfer line moves it).

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    generate, path_of, Asset, Attestations, Lists, Release, Releases, RepoFacts,
};

struct World(Vec<Release>);
impl Releases for World {
    fn all(&self) -> Vec<Release> {
        self.0.clone()
    }
}
struct AllValid;
impl Attestations for AllValid {
    fn verified(&self, _: &Release, _: &Asset) -> bool {
        true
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
fn release(repo: RepoFacts, tag: &str, at: u64, name: &str, vers: &str, sha: &str) -> Release {
    Release {
        repo,
        tag: tag.into(),
        attested_at: at,
        assets: vec![Asset {
            name: name.into(),
            version: vers.into(),
            sha256: sha.into(),
        }],
    }
}
fn files(
    world: &World,
    previous: &BTreeMap<(String, String), fs_tool_index_generator::Row>,
) -> BTreeMap<String, String> {
    generate(world, &AllValid, &Lists::default(), previous).files
}

#[test]
fn k1_the_same_releases_twice_and_in_another_order_give_the_same_bytes() {
    let a = release(
        repo("FreeSynergy-Net/fs-lib-a", 1),
        "v0.1.0",
        10,
        "fs-lib-a",
        "0.1.0",
        "aa",
    );
    let b = release(
        repo("FreeSynergy-Net/fs-lib-b", 2),
        "v0.2.0",
        20,
        "fs-lib-b",
        "0.2.0",
        "bb",
    );
    let one = files(&World(vec![a.clone(), b.clone()]), &BTreeMap::new());
    assert!(one.contains_key(&path_of("fs-lib-a")), "{one:?}");
    assert_eq!(
        one,
        files(&World(vec![a.clone(), b.clone()]), &BTreeMap::new())
    );
    assert_eq!(one, files(&World(vec![b, a]), &BTreeMap::new()));
}

#[test]
fn k2_a_row_that_exists_with_another_checksum_is_red_and_the_repo_is_named() {
    let r = release(
        repo("FreeSynergy-Net/fs-lib-a", 1),
        "v0.1.0",
        10,
        "fs-lib-a",
        "0.1.0",
        "aa",
    );
    let mut previous = BTreeMap::new();
    previous.insert(
        ("fs-lib-a".to_string(), "0.1.0".to_string()),
        fs_tool_index_generator::Row {
            name: "fs-lib-a".into(),
            vers: "0.1.0".into(),
            cksum: "OTHER".into(),
            yanked: false,
        },
    );
    let report = generate(&World(vec![r]), &AllValid, &Lists::default(), &previous);
    assert!(
        report.red.contains_key("FreeSynergy-Net/fs-lib-a"),
        "{:?}",
        report.red
    );
}

#[test]
fn k3_a_second_repo_for_a_name_is_red_and_a_transfer_line_moves_the_name() {
    let first = release(
        repo("FreeSynergy-Net/fs-lib-a", 1),
        "v0.1.0",
        10,
        "fs-shared",
        "0.1.0",
        "aa",
    );
    let second = release(
        repo("FreeSynergy-Net/fs-lib-b", 2),
        "v0.2.0",
        20,
        "fs-shared",
        "0.2.0",
        "bb",
    );
    let world = World(vec![first.clone(), second.clone()]);
    let report = generate(&world, &AllValid, &Lists::default(), &BTreeMap::new());
    assert!(
        report.red.contains_key("FreeSynergy-Net/fs-lib-b"),
        "{:?}",
        report.red
    );
    assert!(!report.red.contains_key("FreeSynergy-Net/fs-lib-a"));
    assert!(report.files[&path_of("fs-shared")].contains("0.1.0"));
    assert!(!report.files[&path_of("fs-shared")].contains("0.2.0"));
    let lists = Lists {
        transfers: vec![(
            "fs-shared".into(),
            "FreeSynergy-Net/fs-lib-a".into(),
            "FreeSynergy-Net/fs-lib-b".into(),
            "0.2.0".into(),
        )],
        ..Lists::default()
    };
    let moved = generate(&world, &AllValid, &lists, &BTreeMap::new());
    assert!(moved.red.is_empty(), "{:?}", moved.red);
    assert!(moved.files[&path_of("fs-shared")].contains("0.2.0"));
}
