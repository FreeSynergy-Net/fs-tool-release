//! Pattern: Arrange-Act-Assert (the tag form: a crate whose name starts with `v` is still read as a per-crate tag).

#[test]
fn a_per_crate_tag_of_a_crate_whose_name_starts_with_v_reads_as_per_crate() {
    let f = fs_tool_allow_list::form_of_ref("refs/tags/vfs-thing-v0.2.1").expect("per-crate form");
    assert_eq!(f.krate.as_deref(), Some("vfs-thing"));
    assert_eq!(f.version, "0.2.1");
    assert_eq!(
        fs_tool_allow_list::form_of_ref("refs/tags/v0.2.1")
            .unwrap()
            .krate,
        None
    );
    assert!(fs_tool_allow_list::form_of_ref("refs/tags/v0.2.1-rc1").is_err());
}
