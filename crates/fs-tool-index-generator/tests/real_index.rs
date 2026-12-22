//! Pattern: Arrange-Act-Assert (the equality proof on the REAL old index: runs only when `FS_CRATES_CHECKOUT` names a checkout of the old
//! index repo; without it the test says so and passes, because CI has no such checkout). Reproduce: `FS_CRATES_CHECKOUT=<dir> cargo test
//! -p fs-tool-index-generator --test real_index -- --nocapture`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fs_tool_index_generator::{
    compare, generate_imports, import_list_from_index, yanks_from_index, CrateFiles, Lists,
};

struct Dir(PathBuf);
impl CrateFiles for Dir {
    fn bytes(&self, name: &str, version: &str) -> Option<Vec<u8>> {
        std::fs::read(
            self.0
                .join("crates")
                .join(name)
                .join(format!("{name}-{version}.crate")),
        )
        .ok()
    }
}

fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(dir).expect("read_dir").flatten() {
        let path = entry.path();
        let rel = path
            .strip_prefix(base)
            .expect("prefix")
            .to_string_lossy()
            .into_owned();
        if path.is_dir() {
            if !matches!(rel.as_str(), ".git" | "crates" | ".github") {
                walk(base, &path, out);
            }
        } else if rel.starts_with("fs/")
            || rel.starts_with("1/")
            || rel.starts_with("2/")
            || rel.starts_with("3/")
            || rel == "config.json"
        {
            out.insert(rel, std::fs::read_to_string(&path).expect("text"));
        }
    }
}

#[test]
fn every_row_of_the_old_index_is_rebuilt_from_its_crate_and_equal() {
    let Some(root) = std::env::var_os("FS_CRATES_CHECKOUT") else {
        eprintln!("FS_CRATES_CHECKOUT is not set: the real-index proof is skipped here");
        return;
    };
    let root = PathBuf::from(root);
    let mut index = BTreeMap::new();
    walk(&root, &root, &mut index);
    let imports = import_list_from_index(&index).expect("import list");
    let lists = Lists {
        yanks: yanks_from_index(&index, "checkout").expect("yanks"),
        ..Lists::default()
    };
    let report = generate_imports(&imports, &Dir(root), &lists, &BTreeMap::new());
    let result = compare(&report.files, &index);
    assert!(report.refused.is_empty(), "{:?}", report.refused);
    assert_eq!(result.rows, imports.len());
    assert!(
        result.rows_equal(),
        "{:?}",
        result.differing_rows.iter().take(10).collect::<Vec<_>>()
    );
}
