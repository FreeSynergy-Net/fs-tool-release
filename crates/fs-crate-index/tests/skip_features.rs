//! Pattern: none (test: the feature closure of a skip; fail closed, the message names the feature that pulls the skipped one in).

use fs_crate_index::features::FeatureGraph;
use serde_json::json;

fn graph(features: &serde_json::Value, deps: &[(&str, bool)]) -> FeatureGraph {
    let deps: Vec<_> = deps
        .iter()
        .map(|(n, o)| json!({"name": n, "optional": o}))
        .collect();
    let meta = json!({"packages": [{"name": "p", "features": features, "dependencies": deps}]});
    FeatureGraph::from_metadata(&meta, "p").unwrap()
}

fn red(g: &FeatureGraph, skip: &[&str]) -> String {
    format!("{:#}", g.without(skip).unwrap_err())
}

#[test]
fn a_clean_skip_leaves_every_other_feature_including_default() {
    let g = graph(
        &json!({"default": ["a"], "a": [], "xcap": ["dep:xcap"]}),
        &[("xcap", true)],
    );
    assert_eq!(g.without(&["xcap"]).unwrap(), ["a", "default"]);
}

#[test]
fn m1_a_default_feature_that_enables_the_skipped_one_is_red() {
    let g = graph(
        &json!({"default": ["xcap"], "xcap": ["dep:xcap"]}),
        &[("xcap", true)],
    );
    assert!(
        red(&g, &["xcap"]).contains("`default` enables `xcap`"),
        "{}",
        red(&g, &["xcap"])
    );
}

#[test]
fn m2_a_dep_entry_of_another_feature_that_enables_the_skipped_dependency_is_red() {
    let g = graph(
        &json!({"full": ["dep:xcap"], "xcap": ["dep:xcap"]}),
        &[("xcap", true)],
    );
    let m = red(&g, &["xcap"]);
    assert!(
        m.contains("`full` enables the optional dependency `xcap`"),
        "{m}"
    );
}

#[test]
fn a_non_skipped_feature_naming_the_skipped_one_is_red_and_named() {
    let g = graph(&json!({"full": ["xcap"], "xcap": []}), &[]);
    assert!(red(&g, &["xcap"]).contains("`full` enables `xcap`"));
}

#[test]
fn the_dep_slash_form_enables_but_the_weak_form_does_not() {
    let strong = graph(
        &json!({"full": ["xcap/foo"], "xcap": ["dep:xcap"]}),
        &[("xcap", true)],
    );
    assert!(red(&strong, &["xcap"]).contains("`full`"));
    let weak = graph(
        &json!({"full": ["xcap?/foo"], "xcap": ["dep:xcap"]}),
        &[("xcap", true)],
    );
    assert!(weak.without(&["xcap"]).is_ok());
}

#[test]
fn the_closure_goes_through_other_features() {
    let g = graph(
        &json!({"default": ["mid"], "mid": ["deep"], "deep": ["xcap"], "xcap": []}),
        &[],
    );
    assert!(red(&g, &["xcap"]).contains("`deep` enables `xcap`"));
}

#[test]
fn the_implicit_feature_of_an_optional_dependency_is_a_feature_and_cannot_come_back() {
    // `xcap` and `other` are optional dependencies that no `[features]` entry names (the metadata of an old cargo may omit them)
    let g = graph(
        &json!({"default": []}),
        &[("xcap", true), ("other", true), ("plain", false)],
    );
    assert!(g.has("xcap") && !g.has("plain"));
    assert_eq!(g.without(&["xcap"]).unwrap(), ["default", "other"]);
    let back = graph(&json!({"full": ["xcap"]}), &[("xcap", true)]);
    assert!(red(&back, &["xcap"]).contains("`full` enables `xcap`"));
    let dep_back = graph(&json!({"full": ["dep:xcap"]}), &[("xcap", true)]);
    assert!(dep_back.without(&["xcap"]).is_err());
}

#[test]
fn default_itself_cannot_be_skipped() {
    let g = graph(&json!({"default": []}), &[]);
    assert!(g.without(&["default"]).is_err());
}

#[test]
fn an_unknown_package_is_an_error() {
    let meta = json!({"packages": []});
    assert!(FeatureGraph::from_metadata(&meta, "p").is_err());
}

#[test]
fn a_strong_dep_slash_entry_enables_the_skipped_dependency_without_a_same_named_feature() {
    // `wl` is only named as `dep:wl` (no implicit feature `wl`), the skipped feature is `cap`
    let g = graph(
        &json!({"cap": ["dep:wl"], "full": ["wl/x"]}),
        &[("wl", true)],
    );
    let m = red(&g, &["cap"]);
    assert!(
        m.contains("`full` enables the optional dependency `wl`"),
        "{m}"
    );
}
