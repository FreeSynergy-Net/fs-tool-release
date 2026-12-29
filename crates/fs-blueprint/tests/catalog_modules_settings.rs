//! The shipped catalog knows the standard `settings` (repo fs-module-settings, tag 0.7.0; the host name, not the repo name) and the check takes it as a known module and version.
mod support;
use fs_blueprint::{check_source, FileCatalog, Kind, KitCatalog, Report, Rules};
use support::{FakeView, TASKS};

fn blueprint(module: &str, kind: &str, version: &str) -> String {
    TASKS.replace("fs-todo", module).replace(
        &format!("name = \"{module}\"\nkind = \"standard\"\nversion = \"0.0.1\""),
        &format!("name = \"{module}\"\nkind = \"{kind}\"\nversion = \"{version}\""),
    )
}

fn check(src: &str) -> Report {
    check_source(
        src,
        &FileCatalog::builtin(),
        &FakeView::standard().with_talk(),
        &Rules::projekt(),
    )
}

fn has(r: &Report, code: &str) -> bool {
    r.errors.iter().any(|e| e.to_string() == code)
}

#[test]
fn the_shipped_catalog_lists_the_settings_tag_as_a_standard() {
    let c = FileCatalog::builtin();
    let m = c.module("settings").expect("listed");
    assert_eq!(m.kind, Kind::Standard);
    assert_eq!(m.tags, ["0.7.0", "0.7.1", "0.8.0"]);
    assert!(
        c.module("fs-module-settings").is_none(),
        "the repo name is not a module name"
    );
}

#[test]
fn the_check_knows_the_module_and_its_tag() {
    let r = check(&blueprint("settings", "standard", "0.7.0"));
    assert!(!has(&r, "module-unknown{name=settings}"), "{:?}", r.errors);
    assert!(!r.errors.iter().any(|e| {
        let t = e.to_string();
        t.starts_with("version-unknown") || t.starts_with("kind-mismatch")
    }));
}

#[test]
fn another_version_or_kind_is_refused() {
    let r = check(&blueprint("settings", "standard", "0.7.2"));
    assert!(has(&r, "version-unknown{module=settings, version=0.7.2}"));
    let r = check(&blueprint("settings", "toolkit", "0.7.0"));
    assert!(has(
        &r,
        "kind-mismatch{module=settings, declared=toolkit, catalog=standard}"
    ));
}
