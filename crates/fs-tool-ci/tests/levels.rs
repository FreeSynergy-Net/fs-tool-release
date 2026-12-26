//! Pattern: Arrange-Act-Assert on the exact findings of the report of 27.12.2026 (the skip-level edges, the foundation exception, the composition root, the four re-exports)
//! with a mutant per rule. The list, the stock and the ratchet are in `levels_data.rs`.

mod levels_support;

use fs_tool_ci::levels::{findings, judge, Data, Kind};
use fs_tool_ci::repo_graph::Data as Graph;
use levels_support::{checkout, found, manifest, word, Hit};

// The skip-level edges of the object repo (layer 4): the host depends on the connector (2) and the format (2) crates, the serve crate on the connector.

#[test]
fn the_object_host_and_serve_skip_the_connector_and_format_layers() {
    let host = manifest(
        "fs-core-object-host",
        "fs-core-contract = \"0.1\"\nfs-core-format-sheet = \"0.1\"\nfs-core-value = \"0.1\"\nfs-core-time = \"0.1\"\nfs-core-door-client = \"0.1\"\n",
    );
    let serve = manifest(
        "fs-core-object-serve",
        "fs-core-connector = \"0.1\"\nfs-core-contract = \"0.1\"\nfs-core-command = \"0.1\"\nfs-core-value = \"0.1\"\n",
    );
    let got = found(
        "fs-core-object",
        &[("host/Cargo.toml", &host), ("serve/Cargo.toml", &serve)],
    );
    assert_eq!(
        got,
        [
            word("fs-core-object-host", Kind::SkipEdge, "fs-core-contract"),
            word(
                "fs-core-object-host",
                Kind::SkipEdge,
                "fs-core-format-sheet"
            ),
            word("fs-core-object-serve", Kind::SkipEdge, "fs-core-connector"),
            word("fs-core-object-serve", Kind::SkipEdge, "fs-core-contract"),
        ]
    );
}

// The registry exception: an edge to code, time, value or command is never a skip edge, from any layer.

#[test]
fn an_edge_to_the_foundation_is_never_a_skip_edge() {
    let m = manifest(
        "fs-core-starter-x",
        "fs-core-code = \"0.1\"\nfs-core-time = \"0.1\"\nfs-core-value = \"0.1\"\nfs-core-command = \"0.1\"\n",
    );
    assert_eq!(
        found("fs-core-starter", &[("Cargo.toml", &m)]),
        Vec::<Hit>::new()
    );
}

// Mutant: the same crate NOT on the foundation list is a skip edge (the list is the one place).

#[test]
fn mutant_a_crate_off_the_foundation_list_is_a_skip_edge() {
    let text = "level = \"information\"\nfoundation = [\"fs-core-code\"]\n";
    let data = Data::parse(text).unwrap();
    let d = checkout(&[(
        "Cargo.toml",
        &manifest("fs-core-door-x", "fs-core-time = \"0.1\"\n"),
    )]);
    let f = findings(&data, &Graph::shipped().unwrap(), "fs-core-door", d.path()).unwrap();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].target, "fs-core-time");
}

// The layer directly below, an own crate and a dev dependency are no skip edges; a build dependency is.

#[test]
fn the_layer_below_an_own_crate_and_a_dev_dependency_do_not_skip() {
    let m = format!(
        "{}[dev-dependencies]\nfs-core-contract = \"0.1\"\n",
        manifest(
            "fs-core-door-service",
            "fs-core-connector = \"0.1\"\nfs-core-door-client = { path = \"../client\" }\n"
        )
    );
    assert_eq!(
        found("fs-core-door", &[("Cargo.toml", &m)]),
        Vec::<Hit>::new()
    );
    let b = "[package]\nname = \"fs-core-door-x\"\nversion = \"0.1.0\"\n[build-dependencies]\nfs-core-format-sheet = \"0.1\"\n";
    assert_eq!(
        found("fs-core-door", &[("Cargo.toml", b)]),
        Vec::<Hit>::new(),
        "the format layer is directly below the door: no skip"
    );
    let b2 = b.replace("fs-core-door-x", "fs-core-object-x");
    assert_eq!(
        found("fs-core-object", &[("Cargo.toml", &b2)]),
        [word(
            "fs-core-object-x",
            Kind::SkipEdge,
            "fs-core-format-sheet"
        )],
        "a build dependency counts"
    );
}

// The composition root: the starter's direct edges are accepted by design, any other crate of the repo is judged.

#[test]
fn the_starter_edges_are_accepted_but_another_crate_of_its_repo_is_not() {
    let starter = manifest(
        "fs-core-starter",
        "fs-core-contract = \"0.1\"\nfs-core-connector = \"0.1\"\nfs-core-os = \"0.1\"\nfs-core-format-command-line = \"0.1\"\nfs-core-format-program-file = \"0.1\"\nfs-core-module = \"0.1\"\nfs-core-value = \"0.1\"\n",
    );
    let other = manifest("fs-core-starter-extra", "fs-core-module = \"0.1\"\n");
    let d = checkout(&[("Cargo.toml", &starter), ("extra/Cargo.toml", &other)]);
    let data = Data::shipped().unwrap();
    let f = findings(
        &data,
        &Graph::shipped().unwrap(),
        "fs-core-starter",
        d.path(),
    )
    .unwrap();
    assert_eq!(f.len(), 7, "{f:?}");
    let (lines, rc) = judge(&data, "fs-core-starter", &f);
    assert_eq!(rc, 0, "information level is green");
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("levels: accepted root edge:"))
            .count(),
        6,
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("fs-core-starter-extra") && l.contains("not in the stock")),
        "{lines:?}"
    );
}

// The four re-exports of the report.

#[test]
fn the_four_re_exports_of_a_lower_layer_are_found() {
    let client = "pub use fs_core_connector::{Checker, ConnectionFacts, Signed};\npub use fs_core_time::TicksSource;\n";
    let guard = "pub use fs_core_contract::ActorId;\n";
    let object = "pub use fs_core_value::{ObjectId, Revision};\n";
    let door = found(
        "fs-core-door",
        &[
            ("client/Cargo.toml", &manifest("fs-core-door-client", "")),
            ("client/src/lib.rs", client),
            ("guard/Cargo.toml", &manifest("fs-core-door-guard", "")),
            ("guard/src/lib.rs", guard),
        ],
    );
    assert_eq!(
        door,
        [
            word("fs-core-door-client", Kind::ReExport, "fs-core-connector"),
            word("fs-core-door-client", Kind::ReExport, "fs-core-time"),
            word("fs-core-door-guard", Kind::ReExport, "fs-core-contract"),
        ]
    );
    let obj = found(
        "fs-core-object",
        &[
            ("Cargo.toml", &manifest("fs-object", "")),
            ("src/lib.rs", object),
        ],
    );
    assert_eq!(obj, [word("fs-object", Kind::ReExport, "fs-core-value")]);
}

// What is no re-export of another layer: the own crate, the own repo, a foreign crate, a private use, a comment, a test file, and `::` / `crate` paths.

#[test]
fn a_use_that_reaches_no_other_layer_is_not_a_re_export() {
    let src = "pub use crate::thing::X;\npub use self::y::Y;\npub use serde::Serialize;\npub(crate) use fs_core_value::ObjectId;\nuse fs_core_value::Revision;\n// pub use fs_core_value::Z;\npub use fs_core_door_service::S;\n";
    let m = manifest("fs-core-door-client", "");
    let got = found(
        "fs-core-door",
        &[
            ("Cargo.toml", &m),
            ("src/lib.rs", src),
            ("tests/t.rs", "pub use fs_core_value::ObjectId;\n"),
        ],
    );
    assert_eq!(got, Vec::<Hit>::new());
}

#[test]
fn a_leading_double_colon_does_not_hide_a_re_export() {
    let m = manifest("fs-core-door-client", "");
    assert_eq!(
        found(
            "fs-core-door",
            &[
                ("Cargo.toml", &m),
                ("src/lib.rs", "pub use ::fs_core_time::T;\n")
            ]
        ),
        [word("fs-core-door-client", Kind::ReExport, "fs-core-time")]
    );
}

// The stock: a listed finding is kept, a finding outside is new (red at level red), a stock line without a finding is gone.
