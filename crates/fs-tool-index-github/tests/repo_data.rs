//! Pattern: Specification (the real data files of this repo: they parse strictly, and every security-listed name of the import data is pinned to
//! exactly one repo, so floor 6 never leaves a listed old name without an owner).

use std::collections::BTreeSet;
use std::path::PathBuf;

use fs_tool_allow_list::Listed;
use fs_tool_index_generator::{
    parse_accepted_workflows, parse_allowed_registries, parse_former_names, parse_import_file,
    parse_pinned_owners, parse_registry_address, parse_skips, parse_transfers, parse_yanks_file,
};

fn data(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn r1_every_data_file_parses_strictly_and_the_two_commit_headers_agree() {
    parse_accepted_workflows(&data("accepted-release-workflows.toml")).expect("workflows");
    parse_transfers(&data("crate-owner-transfers.toml")).expect("transfers");
    parse_skips(&data("crate-skip.toml")).expect("skips");
    parse_allowed_registries(&data("allowed-registries.toml")).expect("registries");
    let former = parse_former_names(&data("former-repo-names.toml")).expect("former names");
    assert_eq!(former.org_id, 360_039_421);
    let addresses = parse_registry_address(&data("registry-address.toml")).expect("address");
    assert_eq!(
        addresses.address,
        "https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates"
    );
    assert_eq!(
        addresses.own_registries(),
        [
            "https://github.com/FreeSynergy-Net/fs-crates",
            "sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/"
        ]
    );
    let (import_commit, imports) = parse_import_file(&data("crate-import.toml")).expect("imports");
    let (yank_commit, _) = parse_yanks_file(&data("crate-yanks.toml")).expect("yanks");
    assert_eq!(import_commit, yank_commit);
    assert!(imports.len() > 1000);
}

#[test]
fn r2_every_security_listed_name_of_the_import_data_is_pinned_and_every_pin_is_listed() {
    let pins = parse_pinned_owners(&data("crate-owners-pinned.toml")).expect("pins");
    let (_, imports) = parse_import_file(&data("crate-import.toml")).expect("imports");
    let security = Listed::parse(&data("security-list.toml"), "");
    let pinned: BTreeSet<&str> = pins.iter().map(|p| p.name.as_str()).collect();
    for pin in &pins {
        let repo = pin.repo.rsplit('/').next().expect("repo name");
        assert!(
            security.contains_in(&pin.name, repo),
            "{} is pinned but not security-listed",
            pin.name
        );
    }
    let owners: BTreeSet<&str> = pins.iter().map(|p| p.name.as_str()).collect();
    for imp in &imports {
        let repo = pins
            .iter()
            .find(|p| p.name == imp.name)
            .map_or("", |p| p.repo.rsplit('/').next().unwrap_or(""));
        if security.contains_in(&imp.name, repo) {
            assert!(
                pinned.contains(imp.name.as_str()),
                "{} is security-listed in the import data and has no pin",
                imp.name
            );
        }
    }
    assert!(!owners.is_empty());
}

#[test]
fn r9_the_real_extra_list_extends_the_import_file_of_the_same_commit_and_round_trips_byte_equal() {
    use fs_tool_index_generator::{parse_additions_file, render_additions_file};
    let text = data("expected-additions.toml");
    let additions = parse_additions_file(&text).expect("the additions list");
    let (source, rows) = (additions.source.clone(), additions.old_index.clone());
    let (import_commit, imports) = parse_import_file(&data("crate-import.toml")).expect("imports");
    assert_eq!(
        source, import_commit,
        "the extra list extends THIS import file"
    );
    assert_eq!(
        render_additions_file(&additions).expect("render"),
        text,
        "a second run gives the same bytes"
    );
    for row in &rows {
        assert!(
            !imports
                .iter()
                .any(|i| i.name == row.name && i.version == row.version),
            "{} {} is also in the import list",
            row.name,
            row.version
        );
    }
    // the non-attested versions of the window: the old index took them after the import source and before the freeze
    let mut found: Vec<(&str, &str, &str)> = rows
        .iter()
        .map(|r| (r.name.as_str(), r.version.as_str(), r.index_commit.as_str()))
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        vec![
            (
                "fs-format-targz",
                "0.0.2",
                "c8bf41e740bdcc35c6b234ac0a640567bfa03d94"
            ),
            (
                "fs-format-targz",
                "0.0.3",
                "5510699ef89424d60e54812071cc850665348ad9"
            ),
            (
                "fs-kernel-scene-stage",
                "0.11.0",
                "1336b9f5a3e1a93fd8a987ab624c1bae30df6670"
            ),
        ]
    );
}

#[test]
fn r10_the_core_name_that_stays_is_pinned_and_a_crate_renamed_before_its_tag_is_not() {
    let pins = parse_pinned_owners(&data("crate-owners-pinned.toml")).expect("pins");
    let repo_of = |name: &str| {
        pins.iter()
            .find(|p| p.name == name)
            .map(|p| p.repo.as_str())
            .unwrap_or_default()
    };
    assert_eq!(repo_of("fs-core-format"), "FreeSynergy-Net/fs-core-format");
    // renamed before any tag (the ruling of the core scope): no index entry under these names
    for name in [
        "fs-core-format-program-file",
        "fs-core-format-target",
        "fs-core-door-service",
        "fs-core-contract",
    ] {
        assert_eq!(repo_of(name), "", "{name}");
    }
    // the name `fs-core-engine-kit` is a real crate of the engine repo again (0.2.0): pinned to it with its two siblings
    for name in [
        "fs-core-engine",
        "fs-core-engine-kit",
        "fs-core-engine-theme",
    ] {
        assert_eq!(repo_of(name), "FreeSynergy-Net/fs-core-engine", "{name}");
    }
}
