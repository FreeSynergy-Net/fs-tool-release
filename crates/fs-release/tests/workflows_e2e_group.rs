//! Pattern: none (test). A push run and a dispatch run of the same ref of `blueprint-e2e` must not share a cancel group: the landing step `full-run` starts the full
//! (dispatch) run while the push run may still run; with one group the push run was cancelled and the check of main turned RED on "a cancelled run is never green".

use std::fs;
use std::path::Path;

use serde_norway::Value;

#[test]
fn the_cancel_group_of_blueprint_e2e_names_the_event() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/blueprint-e2e.yml");
    let w: Value = serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap();
    let group = w["concurrency"]["group"].as_str().unwrap();
    assert!(group.contains("github.event_name"), "{group}");
    assert!(group.contains("github.ref"), "{group}");
}
