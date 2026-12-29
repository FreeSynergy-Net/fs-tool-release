//! Pattern: Arrange-Act-Assert (the REAL `data/expected-additions.toml` of the repository: it parses, it is byte-stable, its attested entries have the
//! shape the tool demands and name exactly the tags and commits that were rowed, and the origin check accepts them against releases that hold exactly
//! these assets and refuses a changed checksum).

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    check_attested_origin, parse_additions_file, render_additions_file, Asset, Release, RepoFacts,
    Report, Row,
};

const REAL: &str = include_str!("../../../data/expected-additions.toml");

const REGISTRY: &str = "FreeSynergy-Net/fs-core-registry";
const OBJECT: &str = "FreeSynergy-Net/fs-core-object";
const REGISTRY_SHA: &str = "edc37e207f784be15730e4f4228a4448ed04272d";
const REGISTRY_SHA_3: &str = "307b57b0a4090f218ca22a9abd70c81dca482e3b";
const REGISTRY_SHA_4: &str = "d17fbc62628d60e324f668cc704035f4ab375ca7";
const OBJECT_SHA: &str = "fc7c33b9db9a38c87f7929a5646581e46def2c17";
const CONNECTION_ROOT: &str = "FreeSynergy-Net/fs-connection-root";
const CONNECTION_ROOT_SHA: &str = "8a504ead0468584eb19ec513e2be5acdb3d15e13";
const RASTER: &str = "FreeSynergy-Net/fs-object-raster";
const RASTER_SHA: &str = "2f92ca2d74e3fdd9d71827547db44b84939dd159";
const STYLESHEET: &str = "FreeSynergy-Net/fs-object-stylesheet";
const GIT: &str = "FreeSynergy-Net/fs-module-git";
const TUF: &str = "FreeSynergy-Net/fs-format-tuf";
const TUF_SHA: &str = "cc58828948a8bdbc256b9b5cbf641f4d1709e4ab";
const PATH: &str = "FreeSynergy-Net/fs-object-path";
const PATH_SHA: &str = "185770b9370ca611efc140e01757e964cc5d68f4";
const GIT_SHA: &str = "d27f24dd0c3e7cdc88ecc84121c1e401978a5f02";
const STYLESHEET_SHA: &str = "a1a66297af719d0b29043d283aaddb740ad48274";

/// The attested entries that must be in the file: crate, version, repo, tag, commit.
const WANTED: [(&str, &str, &str, &str, &str); 36] = [
    ("fs-core-code", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-command", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    (
        "fs-core-registry",
        "0.2.0",
        REGISTRY,
        "v0.2.0",
        REGISTRY_SHA,
    ),
    ("fs-core-time", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-value", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-code", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    (
        "fs-core-command",
        "0.3.0",
        REGISTRY,
        "v0.3.0",
        REGISTRY_SHA_3,
    ),
    (
        "fs-core-registry",
        "0.3.0",
        REGISTRY,
        "v0.3.0",
        REGISTRY_SHA_3,
    ),
    ("fs-core-time", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    ("fs-core-value", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    ("fs-core-code", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    (
        "fs-core-command",
        "0.4.0",
        REGISTRY,
        "v0.4.0",
        REGISTRY_SHA_4,
    ),
    (
        "fs-core-registry",
        "0.4.0",
        REGISTRY,
        "v0.4.0",
        REGISTRY_SHA_4,
    ),
    ("fs-core-time", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    ("fs-core-value", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    ("fs-core-object-text", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    (
        "fs-core-object-text-icu",
        "0.9.0",
        OBJECT,
        "v0.9.0",
        OBJECT_SHA,
    ),
    ("fs-object", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    ("fs-objects", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    (
        "fs-connection-contract",
        "0.1.0",
        CONNECTION_ROOT,
        "v0.1.0",
        CONNECTION_ROOT_SHA,
    ),
    ("fs-object-raster", "0.1.0", RASTER, "v0.1.0", RASTER_SHA),
    (
        "fs-object-stylesheet",
        "0.1.0",
        STYLESHEET,
        "v0.1.0",
        STYLESHEET_SHA,
    ),
    ("fs-module-git", "0.2.0", GIT, "v0.2.0", GIT_SHA),
    ("fs-git-service", "0.2.0", GIT, "v0.2.0", GIT_SHA),
    ("fs-format-tuf", "0.1.1", TUF, "v0.1.1", TUF_SHA),
    ("fs-object-path", "0.1.0", PATH, "v0.1.0", PATH_SHA),
    (
        "fs-object-shortcut",
        "0.1.0",
        "FreeSynergy-Net/fs-object-shortcut",
        "v0.1.0",
        "ba33caf3d168e0e00a60d12bba0ccd3564dae12f",
    ),
    (
        "fs-format-toml",
        "0.1.0",
        "FreeSynergy-Net/fs-format-toml",
        "v0.1.0",
        "e72dd54886bf0a5a437342bc2796592b9cf95661",
    ),
    (
        "fs-format-css",
        "0.1.1",
        "FreeSynergy-Net/fs-format-css",
        "v0.1.1",
        "d21054f817115745c7cd4bd77d654d7ee781ac29",
    ),
    (
        "fs-core-format",
        "0.1.0",
        "FreeSynergy-Net/fs-core-format",
        "v0.1.0",
        "6f52961fd1187a9b544e5880efe5cf0957b9d8b5",
    ),
    (
        "fs-core-characters",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-code",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-command",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-registry",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-time",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-value",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
];

fn hex(text: &str, len: usize) -> bool {
    text.len() == len
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// R-1: the real file parses, and rendering what was parsed gives the same bytes (so a second run gives the same file).
#[test]
fn r1_the_real_file_parses_and_renders_byte_equal() {
    let parsed = parse_additions_file(REAL).expect("the real file parses");
    assert_eq!(render_additions_file(&parsed).unwrap(), REAL);
}

/// R-2: every attested entry has the shape the tool demands.
#[test]
fn r2_every_attested_entry_has_the_demanded_shape() {
    let parsed = parse_additions_file(REAL).unwrap();
    assert_eq!(parsed.attested.len(), WANTED.len());
    for row in &parsed.attested {
        assert_eq!(row.tag, format!("v{}", row.version), "{}", row.name);
        assert!(hex(&row.sha, 40), "{} sha", row.name);
        assert!(hex(&row.sha256, 64), "{} cksum", row.name);
    }
}

/// R-3: the file names exactly the rowed tags and commits (a different commit is a different file).
#[test]
fn r3_the_file_names_exactly_the_rowed_tags_and_commits() {
    let parsed = parse_additions_file(REAL).unwrap();
    for (name, version, repo, tag, sha) in WANTED {
        let row = parsed
            .attested
            .iter()
            .find(|r| r.name == name && r.version == version)
            .unwrap_or_else(|| panic!("{name} {version} is missing"));
        assert_eq!(
            (row.repo.as_str(), row.tag.as_str(), row.sha.as_str()),
            (repo, tag, sha),
            "{name}"
        );
    }
    // the old-index entry of the freeze stays
    assert_eq!(parsed.old_index.len(), 1);
}

fn row_of(name: &str, version: &str, cksum: &str) -> Row {
    Row {
        name: name.into(),
        vers: version.into(),
        cksum: cksum.into(),
        yanked: false,
        deps: Vec::new(),
        features: BTreeMap::new(),
        features2: BTreeMap::new(),
        rust_version: None,
        links: None,
    }
}

/// The releases and the attested report the generator WOULD produce for exactly these entries.
fn world() -> (Vec<Release>, Report) {
    let parsed = parse_additions_file(REAL).unwrap();
    let mut releases: Vec<Release> = Vec::new();
    let mut report = Report::default();
    for row in &parsed.attested {
        let asset = Asset {
            name: row.name.clone(),
            version: row.version.clone(),
            sha256: row.sha256.clone(),
            attested_at: 1,
            run_uri: "run".into(),
        };
        match releases
            .iter_mut()
            .find(|r| r.repo.slug == row.repo && r.tag == row.tag)
        {
            Some(release) => release.assets.push(asset),
            None => releases.push(Release {
                repo: RepoFacts {
                    slug: row.repo.clone(),
                    id: 1,
                    fork: false,
                    archived: false,
                },
                tag: row.tag.clone(),
                tag_commit: row.sha.clone(),
                attested_at: 1,
                assets: vec![asset],
            }),
        }
        report
            .rows
            .entry(row.name.clone())
            .or_default()
            .push(row_of(&row.name, &row.version, &row.sha256));
    }
    (releases, report)
}

/// R-4: against releases that hold exactly these assets and a report that produced them, the origin check accepts every entry; a changed checksum
/// in the report, a missing release and a release at another commit are each refused by name.
#[test]
fn r4_the_origin_check_accepts_the_entries_and_refuses_each_deviation() {
    let parsed = parse_additions_file(REAL).unwrap();
    let (releases, report) = world();
    assert_eq!(
        check_attested_origin(&parsed.attested, &releases, &report),
        Ok(())
    );

    let (_, mut changed) = world();
    changed.rows.get_mut("fs-object").unwrap()[0].cksum = "0".repeat(64);
    let refused = check_attested_origin(&parsed.attested, &releases, &changed).unwrap_err();
    assert_eq!(
        refused.keys().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
        ["fs-object"]
    );

    let without: Vec<Release> = releases
        .iter()
        .filter(|r| r.repo.slug != REGISTRY)
        .cloned()
        .collect();
    let refused = check_attested_origin(&parsed.attested, &without, &report).unwrap_err();
    assert_eq!(
        refused.len(),
        15,
        "the fifteen registry crates (three tags) have no release"
    );

    let mut moved = releases;
    moved
        .iter_mut()
        .find(|r| r.repo.slug == OBJECT)
        .unwrap()
        .tag_commit = "0".repeat(40);
    let refused = check_attested_origin(&parsed.attested, &moved, &report).unwrap_err();
    assert_eq!(
        refused.len(),
        4,
        "the four object crates name another commit"
    );
}
