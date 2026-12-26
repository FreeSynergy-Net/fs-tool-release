//! Pattern: Arrange-Act-Assert (the ways a re-export or a dependency can hide: braced groups, attributes, several lines, `extern crate`, a local alias, a manifest rename,
//! a rename in the workspace table). One row each; the plain cases are in `levels.rs`.

mod levels_support;

use fs_tool_ci::levels::{local_aliases, reexported_crates, Kind};
use levels_support::{found, manifest, word, Hit};

const DOOR: &str = "fs-core-door";
const CLIENT: &str = "fs-core-door-client";

fn reexports(source: &str, extra_manifest: &str) -> Vec<Hit> {
    let m = format!("{}{extra_manifest}", manifest(CLIENT, ""));
    found(DOOR, &[("Cargo.toml", &m), ("src/lib.rs", source)])
}

fn re(target: &str) -> Hit {
    word(CLIENT, Kind::ReExport, target)
}

#[test]
fn a_braced_group_is_read_item_by_item() {
    let got = reexports(
        "pub use {fs_core_time::A, fs_core_connector::{B, C}, self::x::Y};\n",
        "",
    );
    assert_eq!(got, [re("fs-core-connector"), re("fs-core-time")]);
}

#[test]
fn an_attribute_in_front_does_not_hide_a_re_export() {
    let got = reexports(
        "#[doc(inline)] pub use fs_core_time::A;\n#[cfg(feature = \"x\")] #[doc(hidden)] pub use fs_core_connector::B;\n",
        "",
    );
    assert_eq!(got, [re("fs-core-connector"), re("fs-core-time")]);
}

#[test]
fn a_group_over_several_lines_is_read_to_its_semicolon() {
    let src = "pub use {\n    // the clock\n    fs_core_time::A,\n    fs_core_connector::B,\n};\n";
    assert_eq!(
        reexports(src, ""),
        [re("fs-core-connector"), re("fs-core-time")]
    );
    let calls = reexported_crates(src);
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls.iter().all(|(line, _)| *line == 1), "{calls:?}");
}

#[test]
fn a_pub_extern_crate_is_a_re_export() {
    assert_eq!(
        reexports("pub extern crate fs_core_time;\n", ""),
        [re("fs-core-time")]
    );
    assert_eq!(
        reexports("pub extern crate fs_core_time as t;\n", ""),
        [re("fs-core-time")]
    );
}

#[test]
fn a_local_alias_is_followed() {
    let src = "use fs_core_time as t;\npub use t::A;\n";
    assert_eq!(reexports(src, ""), [re("fs-core-time")]);
    let src = "extern crate fs_core_connector as c;\npub use c::B;\n";
    assert_eq!(reexports(src, ""), [re("fs-core-connector")]);
    let src = "pub use fs_core_time as t;\npub use t::A;\n";
    assert_eq!(reexports(src, ""), [re("fs-core-time")]);
    assert_eq!(
        local_aliases("use fs_core_time as t;\nuse x::{a as b};\n")
            .get("t")
            .map(String::as_str),
        Some("fs-core-time")
    );
}

#[test]
fn a_manifest_rename_is_followed() {
    let renamed = "r = { package = \"fs-core-time\", version = \"0.1\" }\n";
    assert_eq!(reexports("pub use r::A;\n", renamed), [re("fs-core-time")]);
    let dashed = "some-name = { package = \"fs-core-connector\", version = \"0.1\" }\n";
    assert_eq!(
        reexports("pub use some_name::B;\n", dashed),
        [re("fs-core-connector")]
    );
}

#[test]
fn a_rename_of_the_workspace_table_is_followed_for_edges_and_re_exports() {
    let root = "[workspace]\nmembers = [\"obj\"]\n[workspace.dependencies]\nx = { path = \"../x\", package = \"fs-core-contract\" }\n";
    let member = "[package]\nname = \"fs-core-object-host\"\nversion = \"0.1.0\"\n[dependencies]\nx.workspace = true\n";
    let got = found(
        "fs-core-object",
        &[
            ("Cargo.toml", root),
            ("obj/Cargo.toml", member),
            ("obj/src/lib.rs", "pub use x::T;\n"),
        ],
    );
    assert_eq!(
        got,
        [
            word("fs-core-object-host", Kind::SkipEdge, "fs-core-contract"),
            word("fs-core-object-host", Kind::ReExport, "fs-core-contract"),
        ]
    );
}

#[test]
fn what_is_no_re_export_stays_none() {
    let src = "use fs_core_time as t;\nuse t::A;\npub(crate) use fs_core_time::B;\nextern crate fs_core_connector as c;\n// pub use fs_core_time::C;\n";
    assert_eq!(reexports(src, ""), Vec::<Hit>::new());
    assert_eq!(
        reexports("pub use unknown_alias::A;\n", ""),
        Vec::<Hit>::new()
    );
}
