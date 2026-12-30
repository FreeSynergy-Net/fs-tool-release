//! The shipped catalog lists EXACTLY the capability keys of fs-interfaces tag v0.4.0 plus `forms` and the later keys `capture`, `workflow`, `recipe`, `tables`, `sound`, `document` and `drawing` (the reference copy `data/capabilities-v0.4.0.txt` carries the source commit): a missing key, an extra key and a wrong order are red.
use fs_blueprint::{FileCatalog, KitCatalog};

const REFERENCE: &str = include_str!("data/capabilities-v0.4.0.txt");
const CATALOG: &str = include_str!("../catalog/fs.toml");

fn reference() -> Vec<&'static str> {
    REFERENCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .collect()
}

fn listed() -> Vec<String> {
    let t: toml::Table = CATALOG.parse().unwrap();
    t["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_reference_has_the_85_keys_of_v0_4_0() {
    assert_eq!(reference().len(), 85);
}

#[test]
fn every_key_of_fs_interfaces_is_known_to_the_check() {
    let c = FileCatalog::builtin();
    for k in reference() {
        assert!(c.capability_known(k), "{k}");
    }
}

#[test]
fn the_catalog_lists_exactly_forms_the_keys_of_fs_interfaces_in_that_order_and_capture() {
    let mut want = vec!["forms".to_string()];
    want.extend(reference().into_iter().map(str::to_string));
    // appended later: key of fs-interfaces 0.5.4 (fs-module-capture)
    want.push("capture".to_string());
    // appended later: the topic key `workflow` (fs-kernel-interfaces 0.6.19, fs-module-workflow)
    want.push("workflow".to_string());
    // appended later: the topic key `recipe` (fs-kernel-interfaces 0.7.0, fs-module-recipe)
    want.push("recipe".to_string());
    // appended later: the topic key `tables` (fs-kernel-interfaces 0.7.2, fs-module-table; needed by the blueprint of fs-data)
    want.push("tables".to_string());
    // appended later: the topic key `sound` (fs-kernel-interfaces 0.7.4, fs-module-sound; needed by the blueprint of fs-sound)
    want.push("sound".to_string());
    // appended later: the topic key `document` (fs-kernel-interfaces 0.7.x, fs-module-document; needed by the blueprint of fs-writers)
    want.push("document".to_string());
    // appended later: the topic key `drawing` (fs-kernel-interfaces capabilities.txt, fs-module-drawing; needed by the blueprint of fs-draw)
    want.push("drawing".to_string());
    // appended later: the topic keys of fs-kernel-interfaces 0.8.5 (picture, weather, donation, message: modules of the same names, order S2)
    for k in ["picture", "weather", "donation", "message"] {
        want.push(k.to_string());
    }
    // appended later: the topic key `screenshots` (module screenshots; needed by the blueprint of fs-screenshots)
    want.push("screenshots".to_string());
    assert_eq!(listed(), want);
}
