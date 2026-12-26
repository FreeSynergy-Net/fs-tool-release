//! Pattern: Arrange-Act-Assert with a mutant per rule (the repo list itself: its shape, no circle between its repos, and the shipped list against the dependency lines of the core heads).

use std::collections::BTreeMap;
use std::fs;

use fs_tool_ci::repo_graph::{findings, Data};

fn red(repo: &str, files: &[(&str, &str)]) -> Vec<String> {
    let d = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let p = d.path().join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    findings(&Data::shipped().unwrap(), repo, d.path()).unwrap()
}

fn manifest(name: &str, deps: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n[dependencies]\n{deps}")
}

#[test]
fn the_shipped_list_is_well_formed_and_holds_the_twelve_repos() {
    let d = Data::shipped().unwrap();
    assert_eq!(d.repo.len(), 12);
    assert_eq!(d.lowest, "fs-core-registry");
}

#[test]
fn no_circle_exists_between_the_repos_of_the_shipped_list() {
    let d = Data::shipped().unwrap();
    let mut deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (a, b) in d.edges() {
        deps.entry(a).or_default().push(b);
    }
    let mut done: Vec<String> = Vec::new();
    let mut left: Vec<String> = d.repo.iter().map(|r| r.name.clone()).collect();
    while !left.is_empty() {
        let ready: Vec<String> = left
            .iter()
            .filter(|n| {
                deps.get(*n)
                    .is_none_or(|ds| ds.iter().all(|x| done.contains(x)))
            })
            .cloned()
            .collect();
        assert!(!ready.is_empty(), "a circle among {left:?}");
        left.retain(|n| !ready.contains(n));
        done.extend(ready);
    }
}

#[test]
fn the_engine_items_use_the_engine_host_the_components_and_the_lowest_repo_only() {
    let d = Data::shipped().unwrap();
    let blinc = d.get("fs-engine-blinc").unwrap();
    for (name, ok) in [
        ("fs-core-engine", true),
        ("fs-core-registry", true),
        ("fs-core-component", true),
        ("fs-core-object", false),
        ("fs-core-compositor", false),
        ("fs-engine-bevy", false),
    ] {
        assert_eq!(d.may_use(blinc, d.get(name).unwrap()), ok, "{name}");
    }
}

// The list itself: each mutant of the data that would allow a circle is refused when the list is read.
#[test]
fn mutant_data_that_would_allow_a_circle_is_refused() {
    let good = include_str!("../../../data/repo-graph.toml");
    assert!(Data::parse(good).is_ok());
    let cases = [
        (
            "an engine host of a higher layer named in only",
            "only = [\"fs-core-engine\", \"fs-core-component\"]",
            "only = [\"fs-core-compositor\"]",
        ),
        (
            "a second repo on the lowest layer",
            "name = \"fs-core-connector\"\nlayer = 2",
            "name = \"fs-core-connector\"\nlayer = 1",
        ),
        (
            "a repo listed twice",
            "name = \"fs-core-door\"",
            "name = \"fs-core-format\"",
        ),
        (
            "a crate owned twice",
            "crates = [\"fs-core-code\", \"fs-core-time\", \"fs-core-value\", \"fs-core-command\"]",
            "crates = [\"fs-core-code\", \"fs-core-code\"]",
        ),
        (
            "a name that is no repo in only",
            "only = [\"fs-core-engine\", \"fs-core-component\"]",
            "only = [\"fs-core-nothing\"]",
        ),
        (
            "a repo without a listed prefix",
            "name = \"fs-core-door\"",
            "name = \"fs-other-door\"",
        ),
    ];
    for (what, from, to) in cases {
        let bad = good.replacen(from, to, 1);
        assert_ne!(bad, good, "{what}: the mutant changed nothing");
        assert!(Data::parse(&bad).is_err(), "{what} was accepted");
    }
}

// The shipped list against the dependency lines of the real core heads (state of 26.12.2026, repo-owned crates only): green, except what the rulings name.
const HEADS: [(&str, &[&str]); 9] = [
    ("fs-core-registry", &["serde"]),
    ("fs-core-engine", &["fs-core-code"]),
    ("fs-core-component", &["fs-core-value"]),
    (
        "fs-core-connector",
        &[
            "fs-core-contract",
            "fs-core-os",
            "fs-core-command",
            "fs-core-value",
        ],
    ),
    (
        "fs-core-door",
        &[
            "fs-core-connector",
            "fs-core-contract",
            "fs-core-os",
            "fs-core-value",
            "fs-core-code",
        ],
    ),
    (
        "fs-core-object",
        &[
            "fs-core-contract",
            "fs-core-door-client",
            "fs-core-time",
            "fs-core-value",
            "fs-core-command",
            "fs-core-connector",
        ],
    ),
    (
        "fs-core-compositor",
        &[
            "fs-core-code",
            "fs-core-engine-contract",
            "fs-core-engine-kit",
            "fs-core-module",
            "fs-core-connector",
            "fs-core-contract",
        ],
    ),
    (
        "fs-core-starter",
        &[
            "fs-core-compositor-contract",
            "fs-core-compositor-kit",
            "fs-core-compositor",
            "fs-core-engine-contract",
        ],
    ),
    (
        "fs-engine-blinc",
        &[
            "fs-core-component",
            "fs-core-engine-contract",
            "fs-core-engine-kit",
        ],
    ),
];

#[test]
fn the_shipped_list_is_green_for_the_dependency_lines_of_the_core_heads() {
    for (repo, deps) in HEADS {
        let lines: String = deps.iter().fold(String::new(), |mut acc, d| {
            acc.push_str(d);
            acc.push_str(" = \"0.1\"\n");
            acc
        });
        let m = manifest(&format!("{repo}-part"), &lines);
        assert_eq!(
            red(repo, &[("Cargo.toml", &m)]),
            Vec::<String>::new(),
            "{repo}"
        );
    }
}

#[test]
fn the_named_removed_crate_of_the_parked_bevy_engine_stays_red_until_it_is_unparked() {
    let m = manifest("fs-engine-bevy", "fs-core-compositor-scene = \"0.1\"\n");
    assert_eq!(red("fs-engine-bevy", &[("Cargo.toml", &m)]).len(), 1);
}
