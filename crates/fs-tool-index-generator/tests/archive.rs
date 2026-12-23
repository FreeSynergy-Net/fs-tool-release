//! Pattern: Arrange-Act-Assert (the archive floors: manifest size and folder).

#![allow(dead_code)]

mod support;

use support::crate_with_manifest_in;

#[test]
fn m11_a_manifest_over_the_cap_is_refused_and_named() {
    let big = format!(
        "[package]\nname = \"fs-lib-a\"\nversion = \"0.1.0\"\n# {}\n",
        "x".repeat(2 * 1024 * 1024)
    );
    let bytes = crate_with_manifest_in("fs-lib-a-0.1.0", &big);
    let err = fs_tool_index_generator::row_from_crate(&bytes, &[]).expect_err("over the cap");
    assert!(err.contains("larger than"), "{err}");
}

#[test]
fn n2_a_manifest_outside_name_version_folder_is_refused() {
    let manifest = "[package]\nname = \"fs-lib-a\"\nversion = \"0.1.0\"\n";
    let bytes = crate_with_manifest_in("something-else", manifest);
    let err = fs_tool_index_generator::row_from_crate(&bytes, &[]).expect_err("wrong folder");
    assert!(err.contains("not in fs-lib-a-0.1.0"), "{err}");
}
