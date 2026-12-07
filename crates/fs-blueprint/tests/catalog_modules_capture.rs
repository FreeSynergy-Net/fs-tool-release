//! The shipped catalog knows the capability key `capture` and the module `capture` (repo fs-module-capture): no version is listed in the file, the tags come from the repo.
use fs_blueprint::{FileCatalog, Kind, KitCatalog, RepoTags, TagSource};

struct Remote(&'static str);

impl TagSource for Remote {
    fn has_tag(&self, repo: &str, version: &str) -> Result<bool, String> {
        Ok(repo == "https://github.com/FreeSynergy-Net/fs-module-capture" && version == self.0)
    }
}

#[test]
fn the_shipped_catalog_lists_the_capability_capture_and_the_module_capture() {
    let c = FileCatalog::builtin();
    assert!(c.capability_known("capture"));
    let m = c.module("capture").expect("listed");
    assert_eq!(m.kind, Kind::Standard);
    assert!(m.tags.is_empty(), "{:?}", m.tags);
    assert!(
        c.module("fs-module-capture").is_none(),
        "the repo name is not a module name"
    );
}

#[test]
fn a_version_of_capture_counts_only_when_its_repo_has_the_tag() {
    assert!(!FileCatalog::builtin().module_tagged("capture", "0.0.1"));
    let c = RepoTags::new(FileCatalog::builtin(), Remote("0.0.1"));
    assert!(c.module_tagged("capture", "0.0.1"));
    assert!(!c.module_tagged("capture", "0.0.2"));
}
