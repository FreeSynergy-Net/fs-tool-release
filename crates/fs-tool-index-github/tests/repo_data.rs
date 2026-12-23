//! Pattern: Specification (the real data files of this repo: they parse strictly, and every security-listed name of the import data is pinned to
//! exactly one repo, so floor 6 never leaves a listed old name without an owner).

use std::collections::BTreeSet;
use std::path::PathBuf;

use fs_tool_allow_list::Listed;
use fs_tool_index_generator::{
    parse_accepted_workflows, parse_allowed_registries, parse_import_file, parse_pinned_owners,
    parse_registry_address, parse_skips, parse_transfers, parse_yanks_file,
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
    let addresses = parse_registry_address(&data("registry-address.toml")).expect("address");
    assert_eq!(
        addresses.address,
        "https://repository.freesynergy.net/crates"
    );
    assert_eq!(
        addresses.own_registries(),
        [
            "https://github.com/FreeSynergy-Net/fs-crates",
            "sparse+https://repository.freesynergy.net/crates/"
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
