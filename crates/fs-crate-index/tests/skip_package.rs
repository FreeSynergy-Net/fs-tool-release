//! Pattern: none (integration test: the `semver-skip-package` line in the semver gate: floors F1 (retired name, published row, pointer text byte-equal) and F2 (the CI job)).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)
#![allow(clippy::many_single_char_names)] // short names for the fixtures of a test

mod pointer_support;
mod skip_support;
mod support;

use std::collections::HashMap;
use std::fs;

use fs_crate_index::Outcome;
use pointer_support::{go, green, tree, Case};
use skip_support::{api, Api};

fn red(r: anyhow::Result<Outcome>) -> String {
    format!("{:#}", r.expect_err("must be red"))
}

#[test]
fn a_generated_pointer_with_a_green_proof_is_skipped_loudly_and_the_tool_is_never_called() {
    let (t, a) = (tree(), green());
    let sum = t.dir.path().join("summary.txt");
    let mut c = Case::new(&a);
    c.summary = Some(&sum);
    // the semver tool given to the gate is a file that does not exist: a call would be an error
    let o = go(&t, &c).unwrap();
    assert!(
        matches!(&o, Outcome::PointerSkipped(v) if v.to_string() == "0.1.11"),
        "{o:?}"
    );
    let notice = fs::read_to_string(&sum).unwrap();
    assert!(
        notice.contains("package fs-demo 0.1.11 NOT semver-checked here"),
        "{notice}"
    );
    assert!(
        notice.contains("because the pointer probe checks it"),
        "{notice}"
    );
    assert!(o.line("fs-demo").contains("NOT checked here"));
}

#[test]
fn one_changed_byte_in_the_pointer_is_red() {
    let a = green();
    for (rel, from, to) in [
        ("Cargo.toml", "edition = \"2021\"", "edition = \"2024\""),
        ("Cargo.toml", "version = \"0.1.11\"", "version = \"0.1.12\""),
        (
            "src/lib.rs",
            "pub use fs_kernel_demo::*;",
            "pub use fs_kernel_demo::*; ",
        ),
        (
            "src/lib.rs",
            "pub use fs_kernel_demo::*;",
            "pub use fs_kernel_demo::x::*;",
        ),
    ] {
        let t = tree();
        let text = t.read(rel);
        assert!(text.contains(from), "{rel}: {from}");
        t.write(rel, &text.replacen(from, to, 1));
        let e = red(go(&t, &Case::new(&a)));
        assert!(
            e.contains("differs from the generated text"),
            "{rel} {to}: {e}"
        );
    }
}

#[test]
fn code_added_to_the_pointer_or_a_stale_feature_list_is_red() {
    let a = green();
    let t = tree();
    t.write(
        "src/lib.rs",
        &format!("{}pub fn sneaked() {{}}\n", t.read("src/lib.rs")),
    );
    assert!(red(go(&t, &Case::new(&a))).contains("first difference at byte"));
    // the new crate gained a feature after the pointer was written: the pointer is stale
    let t = tree();
    let new = t.root().join("crates/new/Cargo.toml");
    fs::write(
        &new,
        format!("{}z = []\n", fs::read_to_string(&new).unwrap()),
    )
    .unwrap();
    assert!(red(go(&t, &Case::new(&a))).contains("differs from the generated text"));
}

#[test]
fn a_normal_crate_with_the_line_is_red() {
    let (t, a) = (tree(), green());
    let mut c = Case::new(&a);
    c.line =
        "semver-skip-package fs-kernel-demo checked-in=owner/demo/check/all because it is normal\n";
    c.package = "fs-kernel-demo";
    let e = red(go(&t, &c));
    assert!(
        e.contains("not a pointer") && e.contains("retired-crate-names"),
        "{e}"
    );
}

#[test]
fn a_retired_name_without_a_published_row_of_this_repo_is_a_leftover_and_red() {
    let a = green();
    // no published row at all (the map lost it: R-7 removed the pair, the line is a leftover)
    let mut t = tree();
    t.rules.map.pairs.retain(|p| p.old != "fs-demo");
    let e = red(go(&t, &Case::new(&a)));
    assert!(e.contains("no published row") && e.contains("R-7"), "{e}");
    // the row belongs to another repo
    let mut t = tree();
    for p in &mut t.rules.map.pairs {
        p.repo = "elsewhere".into();
    }
    assert!(red(go(&t, &Case::new(&a))).contains("no published row"));
}

#[test]
fn a_pointer_without_a_green_proof_is_red() {
    let t = tree();
    for bad in [api("failure"), api("cancelled"), Api(HashMap::new())] {
        let r = go(&t, &Case::new(&bad));
        assert!(r.is_err(), "the proof is not green, the skip must be red");
    }
}

#[test]
fn without_the_data_of_the_tool_the_line_is_red() {
    let (t, a) = (tree(), green());
    let mut c = Case::new(&a);
    c.with_data = false;
    assert!(red(go(&t, &c)).contains("--tool-data"));
}

#[test]
fn a_package_without_the_line_keeps_the_default_path() {
    let (t, a) = (tree(), green());
    let mut c = Case::new(&a);
    c.package = "fs-kernel-demo";
    // the line names fs-demo only: for fs-kernel-demo the gate goes on to the registry, which does not exist here
    let e = red(go(&t, &c));
    assert!(!e.contains("pointer"), "{e}");
}
