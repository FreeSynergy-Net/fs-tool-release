//! Pattern: Arrange-Act-Assert (the ways a re-export or a dependency can hide: braced groups, attributes, several lines, `extern crate`, a local alias, a manifest rename,
//! a rename in the workspace table). One row each; the plain cases are in `levels.rs`.

mod levels_support;

use fs_tool_ci::levels::{read, Kind};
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
    let calls = read(src).unwrap().exports;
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
    let aliases = read("use fs_core_time as t;\nuse x::{a as b};\nuse {fs_core_connector as c};\n")
        .unwrap()
        .aliases;
    assert_eq!(aliases.get("t").map(String::as_str), Some("fs-core-time"));
    assert_eq!(
        aliases.get("c").map(String::as_str),
        Some("fs-core-connector")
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

#[test]
fn a_pub_type_const_or_static_of_another_layer_hands_that_layer_out() {
    let src = "pub type A = fs_core_time::Ticks;\npub type B = Vec<fs_core_connector::Link>;\npub const C: Option<fs_core_contract::Id> = None;\npub static D: fs_core_value::V = todo();\n";
    assert_eq!(
        reexports(src, ""),
        [
            re("fs-core-connector"),
            re("fs-core-contract"),
            re("fs-core-time"),
            re("fs-core-value"),
        ]
    );
    assert_eq!(
        reexports("type A = fs_core_time::T;\npub(crate) type B = fs_core_time::T;\npub type C = Vec<String>;\n", ""),
        Vec::<Hit>::new(),
        "a private alias, a crate alias and a type of the standard library are not findings"
    );
}

#[test]
fn text_in_comments_and_strings_is_no_re_export() {
    let src = "/* pub use fs_core_time::A; */\n// pub use fs_core_time::B;\n/// pub use fs_core_time::C;\nconst S: &str = \"pub use fs_core_time::D;\";\nfn f() { let _ = \"pub use fs_core_time::E;\"; }\n";
    assert_eq!(reexports(src, ""), Vec::<Hit>::new());
}

#[test]
fn a_re_export_inside_a_module_is_found_and_a_file_that_does_not_parse_is_no_pass() {
    assert_eq!(
        reexports("pub mod inner {\n    pub use fs_core_time::A;\n}\n", ""),
        [re("fs-core-time")]
    );
    assert!(read("pub use {;\n").is_err());
    let m = manifest(CLIENT, "");
    let d = levels_support::checkout(&[("Cargo.toml", &m), ("src/lib.rs", "pub use {;\n")]);
    let rc = fs_tool_ci::levels::run(&fs_tool_ci::levels::LevelsArgs {
        repo: Some(DOOR.into()),
        dir: d.path().into(),
        print_stock: false,
        list_ratchet: false,
    });
    assert_eq!(rc, 2);
}
