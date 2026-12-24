//! Pattern: Arrange-Act-Assert (the scratch folder of a step goes away on every way out).

use std::fs;

use fs_release_chain::scratch::RemoveOnDrop;

fn early_exit(dir: &std::path::Path) -> Result<(), String> {
    fs::create_dir_all(dir.join("tree")).map_err(|e| e.to_string())?;
    let _guard = RemoveOnDrop(dir.to_path_buf());
    Err("a step failed before its own cleanup".into())
}

#[test]
fn the_folder_is_removed_when_the_step_fails_early() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("probe-abc");
    assert!(early_exit(&dir).is_err());
    assert!(!dir.exists(), "the probe folder must not stay behind");
}

#[test]
fn a_folder_that_is_already_gone_is_no_error() {
    let root = tempfile::tempdir().unwrap();
    let gone = root.path().join("never-made");
    drop(RemoveOnDrop(gone.clone()));
    assert!(!gone.exists());
}
