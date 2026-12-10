//! The shipped catalog knows the standard `group` (repo fs-module-group, service crate fs-group-service) with every released tag, so a program package that asks for group 0.2.1 (fs-groups) finds it.
use fs_blueprint::{FileCatalog, Kind, KitCatalog};

#[test]
fn the_shipped_catalog_lists_the_group_tags_as_a_standard() {
    let c = FileCatalog::builtin();
    let m = c.module("group").expect("listed");
    assert_eq!(m.kind, Kind::Standard);
    assert_eq!(m.tags, ["0.1.0", "0.1.1", "0.2.0", "0.2.1"]);
    assert!(
        c.module("fs-module-group").is_none(),
        "the repo name is not a module name"
    );
}
