//! Pattern: Arrange-Act-Assert (the attested path on real archives: the row carries the manifest, a refused floor is named, registries other
//! than ours and crates.io are refused unless listed, the spelling of a registry URL does not matter).

#![allow(dead_code)]

mod support;

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    generate, path_of, sha256_hex, Asset, Attestations, Lists, Release, Releases, RepoFacts, Row,
};
use support::{crate_bytes_with, Folder};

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
struct Verdict(Result<(), String>);
impl Attestations for Verdict {
    fn verified(&self, _: &Release, _: &Asset) -> Result<String, String> {
        self.0.clone().map(|()| SIGNER_COMMIT.to_string())
    }
}

const REPO: &str = "FreeSynergy-Net/fs-lib-a";

fn one_release(package_extra: &str, deps: &str) -> (World, Folder) {
    let bytes = crate_bytes_with("fs-lib-a", "0.1.0", package_extra, deps);
    let asset = Asset {
        name: "fs-lib-a".into(),
        version: "0.1.0".into(),
        sha256: sha256_hex(&bytes),
        attested_at: 1,
        run_uri: "run/1".into(),
    };
    let repo = RepoFacts {
        slug: REPO.into(),
        id: 1,
        fork: false,
        archived: false,
    };
    let release = Release {
        repo,
        tag: "v0.1.0".into(),
        tag_commit: "0".repeat(40),
        attested_at: 1,
        assets: vec![asset],
    };
    (
        World(vec![release]),
        Folder(BTreeMap::from([(
            ("fs-lib-a".to_string(), "0.1.0".to_string()),
            bytes,
        )])),
    )
}

fn run(
    world: &World,
    crates: &Folder,
    attest: &Verdict,
    lists: &Lists,
) -> (Option<Row>, BTreeMap<String, String>) {
    let report = generate(world, attest, crates, &NoSecurity, lists, &BTreeMap::new());
    let row = report
        .files
        .get(&path_of("fs-lib-a"))
        .and_then(|t| Row::from_line(t.lines().next()?));
    (row, report.red)
}

#[test]
fn a1_a_new_attested_row_carries_rust_version_links_and_the_requirement_forms() {
    let extra = "rust-version = \"1.85\"\nlinks = \"native\"\n";
    let deps = "tilde = \"~1.2\"\nstar = \"*\"\ncaret = \"1\"\nexact = \"=2.4.0\"";
    let (world, crates) = one_release(extra, deps);
    let (row, red) = run(&world, &crates, &Verdict(Ok(())), &Lists::default());
    let row = row.expect("a row");
    assert!(red.is_empty(), "{red:?}");
    assert_eq!(row.rust_version.as_deref(), Some("1.85"));
    assert_eq!(row.links.as_deref(), Some("native"));
    let req = |n: &str| {
        row.deps
            .iter()
            .find(|d| d.name == n)
            .expect("dep")
            .req
            .clone()
    };
    assert_eq!(
        (
            req("tilde").as_str(),
            req("star").as_str(),
            req("caret").as_str(),
            req("exact").as_str()
        ),
        ("~1.2", "*", "^1", "=2.4.0")
    );
}

#[test]
fn a2_a_failed_floor_is_named_in_the_report() {
    let (world, crates) = one_release("", "");
    let (row, red) = run(
        &world,
        &crates,
        &Verdict(Err("the signer is not an accepted workflow".into())),
        &Lists::default(),
    );
    assert!(row.is_none());
    assert!(
        red[REPO].contains("the signer is not an accepted workflow"),
        "{red:?}"
    );
}

#[test]
fn a3_a_dependency_from_a_third_registry_is_refused_unless_it_is_listed() {
    let deps = "other = { version = \"2\", registry-index = \"https://example.invalid/index\" }";
    let (world, crates) = one_release("", deps);
    let (row, red) = run(&world, &crates, &Verdict(Ok(())), &Lists::default());
    assert!(row.is_none());
    assert!(red[REPO].contains("not allowed"), "{red:?}");
    let allowed = Lists {
        allowed_registries: vec!["https://EXAMPLE.invalid/index/".into()],
        ..Lists::default()
    };
    let (row, red) = run(&world, &crates, &Verdict(Ok(())), &allowed);
    assert!(row.is_some() && red.is_empty(), "{red:?}");
}

/// Our registries as `data/registry-address.toml` gives them (the same function the tool data uses).
fn own_registries() -> Vec<String> {
    fs_tool_index_generator::parse_registry_address(
        "changed_by = \"rows\"\n[[registry]]\nurl = \"https://repository.freesynergy.net/crates\"\n[[old-registry]]\nurl = \"https://github.com/FreeSynergy-Net/fs-crates\"\n",
    )
    .expect("addresses")
    .own_registries()
}

#[test]
fn a4_our_registry_in_another_spelling_is_still_ours_and_written_without_registry() {
    for spelled in [
        "https://github.com/FreeSynergy-Net/fs-crates/",
        "https://github.com/freesynergy-net/fs-crates.git",
        "sparse+https://repository.freesynergy.net/crates/",
    ] {
        let deps = format!("fs-x = {{ version = \"0.1\", registry-index = \"{spelled}\" }}");
        let (world, crates) = one_release("", &deps);
        let lists = Lists {
            own_registries: own_registries(),
            ..Lists::default()
        };
        let (row, red) = run(&world, &crates, &Verdict(Ok(())), &lists);
        assert!(red.is_empty(), "{spelled}: {red:?}");
        assert_eq!(row.expect("a row").deps[0].registry, None, "{spelled}");
    }
}

#[test]
fn a5_bytes_that_do_not_hash_to_the_attested_digest_give_no_row() {
    let (world, mut crates) = one_release("", "");
    crates.0.insert(
        ("fs-lib-a".into(), "0.1.0".into()),
        crate_bytes_with("fs-lib-a", "0.1.0", "", "serde = \"1\""),
    );
    let (row, red) = run(&world, &crates, &Verdict(Ok(())), &Lists::default());
    assert!(row.is_none());
    assert!(red[REPO].contains("not the attested"), "{red:?}");
}

#[test]
fn a5_a_changed_address_in_the_data_changes_which_registry_is_ours() {
    let spelled = "sparse+https://repository.freesynergy.net/crates/";
    let deps = format!("fs-x = {{ version = \"0.1\", registry-index = \"{spelled}\" }}");
    let (world, crates) = one_release("", &deps);
    // the data names another address: the old spelling is then NOT ours any more (judged like a foreign registry, refused)
    let moved = Lists {
        own_registries: vec!["sparse+https://elsewhere.invalid/crates/".to_string()],
        ..Lists::default()
    };
    let (row, red) = run(&world, &crates, &Verdict(Ok(())), &moved);
    assert!(row.is_none() && !red.is_empty(), "{red:?}");
    // no own registry at all (no data): nothing is guessed from a constant
    let (row, red) = run(&world, &crates, &Verdict(Ok(())), &Lists::default());
    assert!(row.is_none() && !red.is_empty(), "{red:?}");
}
